#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]

use std::fs;
use std::path::Path;
use std::process;

#[derive(Debug, Clone, PartialEq, Eq)]
struct SemverParts {
    major: u32,
    minor: u32,
    patch: u32,
    suffix: String,
}

impl SemverParts {
    fn parse(raw: &str) -> Result<Self, String> {
        let trimmed = raw.trim();
        let (core, suffix) = match trimmed.find('-') {
            Some(idx) => (&trimmed[..idx], trimmed[idx..].to_owned()),
            None => (trimmed, String::new()),
        };

        let mut parts = core.split('.');
        let major = parts
            .next()
            .and_then(|s| s.parse::<u32>().ok())
            .ok_or_else(|| format!("Invalid major version in '{trimmed}'"))?;
        let minor = parts
            .next()
            .and_then(|s| s.parse::<u32>().ok())
            .ok_or_else(|| format!("Invalid minor version in '{trimmed}'"))?;
        let patch = parts
            .next()
            .and_then(|s| s.parse::<u32>().ok())
            .ok_or_else(|| format!("Invalid patch version in '{trimmed}'"))?;

        if parts.next().is_some() {
            return Err(format!("Unexpected extra version segment in '{trimmed}'"));
        }

        Ok(Self {
            major,
            minor,
            patch,
            suffix,
        })
    }

    fn bump_patch(&self) -> Self {
        let mut major = self.major;
        let mut minor = self.minor;
        let mut patch = self.patch + 1;

        if patch > 99 {
            patch = 0;
            minor += 1;
            if minor > 99 {
                minor = 0;
                major += 1;
            }
        }

        Self {
            major,
            minor,
            patch,
            suffix: self.suffix.clone(),
        }
    }

    fn format(&self) -> String {
        format!(
            "{}.{}.{}{}",
            self.major, self.minor, self.patch, self.suffix
        )
    }
}

fn extract_cargo_toml_version(toml: &str) -> Result<String, String> {
    let mut in_package = false;
    for line in toml.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            in_package = trimmed == "[package]";
            continue;
        }
        if in_package && let Some(rest) = trimmed.strip_prefix("version") {
            let rest = rest.trim_start();
            if let Some(after_eq) = rest.strip_prefix('=') {
                let val = after_eq.trim().trim_matches('"');
                if !val.is_empty() {
                    return Ok(val.to_owned());
                }
            }
        }
    }
    Err("Could not find [package] version in Cargo.toml".to_owned())
}

fn replace_once_in_section(
    content: &str,
    section_header: &str,
    match_line: &str,
    old_val: &str,
    new_val: &str,
    file_label: &str,
) -> Result<String, String> {
    let newline = if content.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let trailing_newline = content.ends_with('\n');
    let mut in_section = false;
    let mut replaced = false;
    let mut out = Vec::new();

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            in_section = trimmed == section_header;
        }
        if in_section
            && !replaced
            && trimmed == match_line
            && let Some(idx) = line.find(old_val)
        {
            let mut updated = String::with_capacity(line.len() + new_val.len());
            updated.push_str(&line[..idx]);
            updated.push_str(new_val);
            updated.push_str(&line[idx + old_val.len()..]);
            out.push(updated);
            replaced = true;
            continue;
        }
        out.push(line.to_owned());
    }

    if !replaced {
        return Err(format!(
            "Failed to find '{match_line}' inside {section_header} in {file_label}"
        ));
    }

    let mut joined = out.join(newline);
    if trailing_newline {
        joined.push_str(newline);
    }
    Ok(joined)
}

fn update_cargo_lock(content: &str, old_ver: &str, new_ver: &str) -> Result<String, String> {
    let newline = if content.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let trailing_newline = content.ends_with('\n');
    let expected_ver_line = format!(r#"version = "{old_ver}""#);
    let mut in_pkg = false;
    let mut is_lustpress = false;
    let mut replaced = false;
    let mut out = Vec::new();

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed == "[[package]]" {
            in_pkg = true;
            is_lustpress = false;
        } else if trimmed.starts_with('[') {
            in_pkg = false;
            is_lustpress = false;
        } else if in_pkg && trimmed == r#"name = "lustpress""# {
            is_lustpress = true;
        } else if in_pkg
            && is_lustpress
            && !replaced
            && trimmed == expected_ver_line
            && let Some(idx) = line.find(old_ver)
        {
            let mut updated = String::with_capacity(line.len() + new_ver.len());
            updated.push_str(&line[..idx]);
            updated.push_str(new_ver);
            updated.push_str(&line[idx + old_ver.len()..]);
            out.push(updated);
            replaced = true;
            continue;
        }
        out.push(line.to_owned());
    }

    if !replaced {
        return Err("Failed to find lustpress package version in Cargo.lock".to_owned());
    }

    let mut joined = out.join(newline);
    if trailing_newline {
        joined.push_str(newline);
    }
    Ok(joined)
}

fn update_swagger_version(
    content: &str,
    old_ver: &str,
    new_ver: &str,
    file_label: &str,
) -> Result<String, String> {
    let needle = format!(r#""version": "{old_ver}""#);
    let replacement = format!(r#""version": "{new_ver}""#);
    let Some(idx) = content.find(&needle) else {
        return Err(format!("Failed to find {needle} in {file_label}"));
    };

    let mut updated = String::with_capacity(content.len() + new_ver.len());
    updated.push_str(&content[..idx]);
    updated.push_str(&replacement);
    updated.push_str(&content[idx + needle.len()..]);
    Ok(updated)
}

fn run(args: &[String]) -> Result<(), String> {
    let mut dry_run = false;
    let mut explicit_version: Option<String> = None;

    for arg in args {
        if arg == "--dry-run" || arg == "-n" {
            dry_run = true;
        } else if arg == "--help" || arg == "-h" {
            println!("Usage: chore_release [--dry-run] [MAJOR.MINOR.PATCH[-suffix]]");
            return Ok(());
        } else if arg.starts_with('-') {
            return Err(format!("Unknown flag: {arg}"));
        } else if explicit_version.is_none() {
            explicit_version = Some(arg.clone());
        } else {
            return Err(format!("Unexpected argument: {arg}"));
        }
    }

    let toml_path = Path::new("Cargo.toml");
    let lock_path = Path::new("Cargo.lock");
    let swagger_path = Path::new("resources/swagger.json");

    let toml_raw = fs::read_to_string(toml_path)
        .map_err(|e| format!("Failed to read {}: {e}", toml_path.display()))?;
    let old_version = extract_cargo_toml_version(&toml_raw)?;
    let parsed_old = SemverParts::parse(&old_version)?;

    let new_version = match explicit_version {
        Some(v) => SemverParts::parse(&v)?.format(),
        None => parsed_old.bump_patch().format(),
    };

    if new_version == old_version {
        return Err(format!("Version is already {new_version}"));
    }

    let lock_raw = fs::read_to_string(lock_path)
        .map_err(|e| format!("Failed to read {}: {e}", lock_path.display()))?;
    let swagger_raw = fs::read_to_string(swagger_path)
        .map_err(|e| format!("Failed to read {}: {e}", swagger_path.display()))?;

    let expected_toml_line = format!(r#"version = "{old_version}""#);
    let new_toml = replace_once_in_section(
        &toml_raw,
        "[package]",
        &expected_toml_line,
        &old_version,
        &new_version,
        "Cargo.toml",
    )?;
    let new_lock = update_cargo_lock(&lock_raw, &old_version, &new_version)?;
    let new_swagger = update_swagger_version(
        &swagger_raw,
        &old_version,
        &new_version,
        "resources/swagger.json",
    )?;

    let updated_files = ["Cargo.toml", "Cargo.lock", "resources/swagger.json"];

    if dry_run {
        println!("[dry-run] Would bump version: {old_version} => {new_version}");
        println!("[dry-run] Files: {}", updated_files.join(", "));
        return Ok(());
    }

    fs::write(toml_path, new_toml)
        .map_err(|e| format!("Failed to write {}: {e}", toml_path.display()))?;
    fs::write(lock_path, new_lock)
        .map_err(|e| format!("Failed to write {}: {e}", lock_path.display()))?;
    fs::write(swagger_path, new_swagger)
        .map_err(|e| format!("Failed to write {}: {e}", swagger_path.display()))?;

    println!("Bumped version: {old_version} => {new_version}");
    println!("Updated: {}", updated_files.join(", "));
    println!("ci(release, cargo): bump manifest to {new_version}");
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Err(err) = run(&args) {
        eprintln!("Error: {err}");
        process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bumps_patch_and_rolls_over_at_99() {
        assert_eq!(
            SemverParts::parse("9.1.11")
                .expect("valid")
                .bump_patch()
                .format(),
            "9.1.12"
        );
        assert_eq!(
            SemverParts::parse("9.1.99-alpha")
                .expect("valid")
                .bump_patch()
                .format(),
            "9.2.0-alpha"
        );
        assert_eq!(
            SemverParts::parse("9.99.99")
                .expect("valid")
                .bump_patch()
                .format(),
            "10.0.0"
        );
        assert!(SemverParts::parse("9.1").is_err());
    }

    #[test]
    fn updates_toml_lock_and_swagger_preserving_other_packages() {
        let toml = "[package]\nname = \"lustpress\"\nversion = \"9.1.11\"\n\n[dependencies]\nbytes = \"1\"\n";
        let out_toml = replace_once_in_section(
            toml,
            "[package]",
            "version = \"9.1.11\"",
            "9.1.11",
            "9.1.12",
            "Cargo.toml",
        )
        .expect("toml updated");
        assert!(out_toml.contains("version = \"9.1.12\""));

        let lock = "[[package]]\nname = \"libc\"\nversion = \"9.1.11\"\n\n[[package]]\nname = \"lustpress\"\nversion = \"9.1.11\"\n";
        let out_lock = update_cargo_lock(lock, "9.1.11", "9.1.12").expect("lock");
        assert!(out_lock.contains("name = \"libc\"\nversion = \"9.1.11\""));
        assert!(out_lock.contains("name = \"lustpress\"\nversion = \"9.1.12\""));

        let swagger = "{\r\n  \"info\": {\r\n    \"version\": \"9.1.11\"\r\n  }\r\n}\r\n";
        let out_swagger =
            update_swagger_version(swagger, "9.1.11", "9.1.12", "resources/swagger.json")
                .expect("swagger");
        assert!(out_swagger.contains("\"version\": \"9.1.12\""));
        assert!(out_swagger.contains("\r\n"));
    }
}
