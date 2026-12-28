//! Pure browser logic. Uses only `std`, so it can be unit-tested anywhere.

/// Marker stored for the built-in start page.
pub const HOME: &str = "home";
pub const MAX_TABS: usize = 20;
const SEARCH: &str = "https://www.google.com/search?q=";

/// Percent-encodes a search query (space becomes `+`).
pub fn encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

fn split_host(t: &str) -> &str {
    let end = t.find(['/', '?', '#']).unwrap_or(t.len());
    let hostport = &t[..end];
    match hostport.rsplit_once(':') {
        Some((h, p)) if !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) => h,
        _ => hostport,
    }
}

fn is_ipv4(h: &str) -> bool {
    let parts: Vec<&str> = h.split('.').collect();
    parts.len() == 4 && parts.iter().all(|p| !p.is_empty() && p.len() <= 3 && p.bytes().all(|b| b.is_ascii_digit()))
}

fn is_domain(h: &str) -> bool {
    let parts: Vec<&str> = h.split('.').collect();
    if parts.len() < 2 {
        return false;
    }
    let tld = parts[parts.len() - 1];
    parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_alphanumeric() || c == '-'))
        && tld.chars().count() >= 2
        && tld.chars().all(|c| c.is_alphabetic())
}

/// Turns what the user typed into a URL to open, or a Google search.
pub fn resolve(input: &str) -> String {
    let t = input.trim();
    if t.is_empty() {
        return HOME.to_string();
    }
    let lower = t.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        return t.to_string();
    }
    if !t.chars().any(char::is_whitespace) {
        let host = split_host(t);
        if host == "localhost" || is_ipv4(host) {
            return format!("http://{t}");
        }
        if is_domain(host) {
            return format!("https://{t}");
        }
    }
    format!("{SEARCH}{}", encode(t))
}

/// Accepts a link handed over by another app: plain http(s) only.
pub fn incoming_url(raw: &str) -> Option<String> {
    let t = raw.trim();
    let lower = t.to_ascii_lowercase();
    let rest = lower.strip_prefix("https://").or_else(|| lower.strip_prefix("http://"))?;
    if rest.is_empty() || rest.starts_with('/') || t.len() > 8192 || t.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return None;
    }
    Some(t.to_string())
}

/// Accepts only the three known theme names.
pub fn theme_name(v: &str) -> Option<&'static str> {
    match v {
        "light" => Some("light"),
        "dark" => Some("dark"),
        "system" => Some("system"),
        _ => None,
    }
}

/// Host name of a URL without `www.`, port or credentials.
pub fn host_of(url: &str) -> String {
    let rest = url.split_once("://").map(|x| x.1).unwrap_or(url);
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let auth = &rest[..end];
    let auth = auth.rsplit_once('@').map(|x| x.1).unwrap_or(auth);
    let host = match auth.rsplit_once(':') {
        Some((h, p)) if !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) => h,
        _ => auth,
    };
    host.strip_prefix("www.").unwrap_or(host).to_string()
}

pub fn title_of(url: &str) -> String {
    if url == HOME {
        "الرئيسية".to_string()
    } else {
        host_of(url)
    }
}

/// The list of open tabs. Each tab is remembered by its URL.
#[derive(Clone, Debug, PartialEq)]
pub struct Tabs {
    pub urls: Vec<String>,
    pub active: usize,
}

impl Tabs {
    pub fn new() -> Self {
        Tabs { urls: vec![HOME.to_string()], active: 0 }
    }

    pub fn from_parts(urls: Vec<String>, active: usize) -> Self {
        if urls.is_empty() {
            return Self::new();
        }
        let active = active.min(urls.len() - 1);
        Tabs { urls, active }
    }

    pub fn current(&self) -> &str {
        &self.urls[self.active]
    }

    pub fn set_current(&mut self, url: String) {
        self.urls[self.active] = url;
    }

    /// Opens a new start-page tab and makes it active. False when the limit is reached.
    pub fn open_new(&mut self) -> bool {
        if self.urls.len() >= MAX_TABS {
            return false;
        }
        self.urls.push(HOME.to_string());
        self.active = self.urls.len() - 1;
        true
    }

    pub fn switch(&mut self, i: usize) -> bool {
        if i < self.urls.len() {
            self.active = i;
            true
        } else {
            false
        }
    }

    /// Closes a tab. Returns true when the visible tab changed.
    pub fn close(&mut self, i: usize) -> bool {
        if i >= self.urls.len() {
            return false;
        }
        let was_active = i == self.active;
        self.urls.remove(i);
        if self.urls.is_empty() {
            *self = Self::new();
            return true;
        }
        if i < self.active {
            self.active -= 1;
        }
        if self.active >= self.urls.len() {
            self.active = self.urls.len() - 1;
        }
        was_active
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_input() {
        assert_eq!(resolve(""), HOME);
        assert_eq!(resolve("   "), HOME);
        assert_eq!(resolve("example.com"), "https://example.com");
        assert_eq!(resolve("ar.wikipedia.org/wiki/X?a=1"), "https://ar.wikipedia.org/wiki/X?a=1");
        assert_eq!(resolve("HTTP://A.B/c"), "HTTP://A.B/c");
        assert_eq!(resolve("localhost:3000/x"), "http://localhost:3000/x");
        assert_eq!(resolve("192.168.1.1"), "http://192.168.1.1");
        assert_eq!(resolve("hello world"), "https://www.google.com/search?q=hello+world");
        assert_eq!(resolve("foo.bar baz"), "https://www.google.com/search?q=foo.bar+baz");
        assert_eq!(resolve("weather"), "https://www.google.com/search?q=weather");
        assert_eq!(resolve("a.b"), "https://www.google.com/search?q=a.b");
        assert_eq!(resolve("مرحبا"), "https://www.google.com/search?q=%D9%85%D8%B1%D8%AD%D8%A8%D8%A7");
        assert_eq!(resolve("1+1=2"), "https://www.google.com/search?q=1%2B1%3D2");
    }

    #[test]
    fn incoming_links() {
        assert_eq!(incoming_url("https://example.com/a?b=1"), Some("https://example.com/a?b=1".into()));
        assert_eq!(incoming_url("  HTTP://x.org "), Some("HTTP://x.org".into()));
        assert_eq!(incoming_url("javascript:alert(1)"), None);
        assert_eq!(incoming_url("intent://x#Intent;end"), None);
        assert_eq!(incoming_url("file:///sdcard/x.html"), None);
        assert_eq!(incoming_url("https://"), None);
        assert_eq!(incoming_url("https:///x"), None);
        assert_eq!(incoming_url("https://a.b/x y"), None);
        assert_eq!(incoming_url(""), None);
    }

    #[test]
    fn themes() {
        assert_eq!(theme_name("dark"), Some("dark"));
        assert_eq!(theme_name("system"), Some("system"));
        assert_eq!(theme_name("</script>"), None);
        assert_eq!(theme_name(""), None);
    }

    #[test]
    fn host_names() {
        assert_eq!(host_of("https://user@www.example.com:8080/x?y#z"), "example.com");
        assert_eq!(host_of("http://a.b"), "a.b");
        assert_eq!(title_of(HOME), "الرئيسية");
        assert_eq!(title_of("https://m.youtube.com/watch?v=1"), "m.youtube.com");
    }

    #[test]
    fn tabs() {
        let mut t = Tabs::new();
        t.set_current("https://a.com".into());
        assert!(t.open_new());
        t.set_current("https://b.com".into());
        assert!(t.open_new());
        t.set_current("https://c.com".into());
        assert_eq!(t.active, 2);
        // close a tab before the active one: same page stays visible
        assert!(!t.close(0));
        assert_eq!((t.active, t.current()), (1, "https://c.com"));
        // switch and close the active one
        assert!(t.switch(0));
        assert!(t.close(0));
        assert_eq!((t.urls.len(), t.active, t.current()), (1, 0, "https://c.com"));
        // closing the last tab leaves one fresh home tab
        assert!(t.close(0));
        assert_eq!(t, Tabs::new());
        assert!(!t.close(5));
        assert!(!t.switch(9));
        assert_eq!(Tabs::from_parts(vec![], 3), Tabs::new());
        assert_eq!(Tabs::from_parts(vec!["x".into(), "y".into()], 9).active, 1);
        for _ in 0..40 {
            t.open_new();
        }
        assert_eq!(t.urls.len(), MAX_TABS);
    }
}
