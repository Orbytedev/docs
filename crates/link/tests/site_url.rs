use suds_link::{is_site_url, parse_site_url};

#[test]
fn site_urls_become_addresses() {
    for (url, address) in [
        (
            "https://docs.silabs.com/zigbee/9.1.0/boot/02-format#header",
            "leaf://boot/02-format#header",
        ),
        ("http://DOCS.silabs.com/zigbee/latest/boot/api/clock", "leaf://boot/api/clock"),
        ("https://docs.silabs.com/zigbee/9.1.0/boot/?q=1", "leaf://boot"),
        ("https://docs.silabs.com/d/boot/0.2/02-format", "leaf://boot/02-format"),
        ("https://docs.silabs.com/d/boot", "leaf://boot"),
        ("https://docs.silabs.com/zigbee/9.1.0/", "space://zigbee@9.1.0"),
        ("https://docs.silabs.com/zigbee/latest", "space://zigbee"),
        ("https://docs.silabs.com/zigbee", "space://zigbee"),
    ] {
        assert!(is_site_url(url), "{url}");
        assert_eq!(parse_site_url(url).unwrap().to_string(), address, "{url}");
    }
}

#[test]
fn site_urls_without_a_matching_address() {
    for url in [
        "https://docs.silabs.com",
        "https://docs.silabs.com/?q",
        "https://docs.silabs.com/d",
        "https://docs.silabs.com/a/1/B%20c",
    ] {
        assert!(is_site_url(url), "{url}");
        assert_eq!(parse_site_url(url), None, "{url}");
    }
}

#[test]
fn other_urls_are_not_site_urls() {
    for url in [
        "https://docs.silabs.com.example.com/a",
        "https://www.silabs.com/a",
        "docs.silabs.com/a",
        "leaf://boot",
    ] {
        assert!(!is_site_url(url), "{url}");
        assert_eq!(parse_site_url(url), None, "{url}");
    }
}
