use serde_json::Value;

pub const GITHUB_OWNER: &str = "works-nikhil";
pub const GITHUB_REPO: &str = "lumen-wiz";

pub fn check(_lang: &str) -> String {
    if GITHUB_OWNER.is_empty() || GITHUB_REPO.is_empty() {
        return "No release repository is configured yet. Set GITHUB_OWNER and GITHUB_REPO in src/update.rs.".into();
    }

    let url = format!("https://api.github.com/repos/{GITHUB_OWNER}/{GITHUB_REPO}/releases/latest");
    let response = ureq::get(&url)
        .set("User-Agent", "lumen")
        .set("Accept", "application/vnd.github+json")
        .call();

    let response = match response {
        Ok(response) => response,
        Err(ureq::Error::Status(404, _)) => {
            return "No releases have been published yet.".into();
        }
        Err(_) => {
            return "Could not check for updates.".into();
        }
    };

    let body = match response.into_string() {
        Ok(body) => body,
        Err(_) => {
            return "Could not check for updates.".into();
        }
    };
    let value: Value = match serde_json::from_str(&body) {
        Ok(value) => value,
        Err(_) => {
            return "Could not check for updates.".into();
        }
    };
    let latest = value
        .get("tag_name")
        .and_then(|tag| tag.as_str())
        .unwrap_or("")
        .trim_start_matches('v');
    let current = env!("CARGO_PKG_VERSION");
    if latest.is_empty() || latest == current {
        "You are on the latest version.".into()
    } else {
        format!("A newer version ({latest}) is available. Download it from GitHub Releases.")
    }
}
