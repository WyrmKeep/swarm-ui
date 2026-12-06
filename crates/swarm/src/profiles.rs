use std::fs;
use std::path::{Path, PathBuf};

use swarm_tape::Profile;

fn unquote(value: &str) -> &str {
    let value = value.trim();
    value
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
        .or_else(|| {
            value
                .strip_prefix('\'')
                .and_then(|rest| rest.strip_suffix('\''))
        })
        .unwrap_or(value)
}

fn list(value: &str) -> Vec<String> {
    value
        .trim()
        .trim_start_matches('[')
        .trim_end_matches(']')
        .split(',')
        .map(|item| unquote(item).to_owned())
        .filter(|item| !item.is_empty())
        .collect()
}

pub fn parse(text: &str) -> Option<Profile> {
    let mut lines = text.lines();
    if lines.next()?.trim() != "---" {
        return None;
    }
    let mut profile = Profile {
        name: String::new(),
        model: String::new(),
        tools: None,
        about: String::new(),
        typical: None,
    };
    let mut open: Option<&str> = None;
    for line in lines {
        if line.trim() == "---" {
            break;
        }
        if let Some(item) = line.trim_start().strip_prefix("- ")
            && line.starts_with([' ', '-'])
        {
            if open == Some("tools") {
                profile
                    .tools
                    .get_or_insert_default()
                    .push(unquote(item).to_owned());
            }
            continue;
        }
        if line.starts_with([' ', '\t']) {
            if open == Some("description") {
                if !profile.about.is_empty() {
                    profile.about.push(' ');
                }
                profile.about.push_str(line.trim());
            }
            continue;
        }
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let (key, value) = (key.trim(), value.trim());
        open = Some(key);
        let folded = matches!(value, "" | ">" | ">-" | "|" | "|-");
        match key {
            "name" => profile.name = unquote(value).to_owned(),
            "model" => profile.model = unquote(value).to_owned(),
            "description" if !folded => profile.about = unquote(value).to_owned(),
            "tools" if !folded => profile.tools = Some(list(value)),
            "tools" => profile.tools = Some(Vec::new()),
            _ => {}
        }
    }
    (!profile.name.is_empty()).then_some(profile)
}

pub fn dirs(cwd: &Path) -> Vec<PathBuf> {
    let var = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty());
    let home = PathBuf::from(var("HOME").unwrap_or_default());
    let agent = var("PI_CODING_AGENT_DIR").map_or_else(|| home.join(".omp/agent"), PathBuf::from);
    vec![
        cwd.join(".omp/agents"),
        cwd.join(".claude/agents"),
        agent.join("agents"),
        home.join(".claude/agents"),
    ]
}

pub fn discover(cwd: &Path) -> Vec<Profile> {
    let mut found: Vec<Profile> = Vec::new();
    for dir in dirs(cwd) {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        let mut files: Vec<PathBuf> = entries
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "md"))
            .collect();
        files.sort();
        for file in files {
            let Some(profile) = fs::read_to_string(file).ok().as_deref().and_then(parse) else {
                continue;
            };
            if !found.iter().any(|known| known.name == profile.name) {
                found.push(profile);
            }
        }
    }
    found
}
