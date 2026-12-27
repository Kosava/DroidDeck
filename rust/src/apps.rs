use std::{fs, path::Path};

#[derive(Debug, PartialEq, Clone)]
pub struct App {
    pub name: String,
    pub package: String,
    pub icon: String,
}

pub fn valid(s: &str) -> bool {
    s.starts_with(|c: char| c.is_ascii_alphabetic())
        && s.contains('.')
        && s.split('.').all(|part| {
            !part.is_empty() && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        })
}

fn parse(package: &str, text: &str) -> Option<App> {
    if !valid(package) {
        return None;
    }
    let mut lines = text.lines().map(str::trim);
    lines.find(|s| *s == "[Desktop Entry]")?;
    let mut app = App {
        name: package.into(),
        package: package.into(),
        icon: String::new(),
    };
    for line in lines.take_while(|s| !s.starts_with('[')) {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        match key.trim() {
            "NoDisplay" | "Hidden" if value.trim().eq_ignore_ascii_case("true") => return None,
            "Name" if !value.trim().is_empty() => app.name = value.trim().into(),
            "Icon" => app.icon = value.trim().into(),
            _ => (),
        }
    }
    Some(app)
}

pub fn list(dir: &Path) -> std::io::Result<Vec<App>> {
    let mut apps = vec![];
    if !dir.try_exists()? {
        return Ok(apps);
    }
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if let Some(package) = path
            .file_name()
            .and_then(|s| s.to_str())
            .and_then(|s| s.strip_prefix("waydroid."))
            .and_then(|s| s.strip_suffix(".desktop"))
            && path.is_file()
            && let Ok(text) = fs::read_to_string(&path)
            && let Some(app) = parse(package, &text)
        {
            apps.push(app)
        }
    }
    apps.sort_by_cached_key(|a| (a.name.to_lowercase(), a.package.clone()));
    Ok(apps)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sections() {
        let a = parse(
            "org.demo",
            "[Desktop Entry]\nName=Igra\nIcon=/a.png\n[Desktop Action]\nName=Drugo",
        )
        .unwrap();
        assert_eq!(a.name, "Igra");
        assert_eq!(a.icon, "/a.png");
    }
    #[test]
    fn hidden() {
        assert!(parse("org.demo", "[Desktop Entry]\nNoDisplay=true").is_none());
    }
    #[test]
    fn packages() {
        for s in ["a..b", "--help", "org.demo x", "a."] {
            assert!(!valid(s))
        }
        assert!(valid("org.demo_2"))
    }
}
