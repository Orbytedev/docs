use suds_link::{AddressError, parse};
use suds_model::{Id, Ref};

#[test]
fn valid_addresses_round_trip() {
    for address in [
        "leaf://bootloader-guide",
        "leaf://bootloader-guide#header",
        "leaf://bootloader-guide/02-format",
        "leaf://bootloader-guide/api/clock#header",
        "space://bluetooth",
        "space://bluetooth/bootloader-guide",
        "space://bluetooth/bootloader-guide/02-format#header",
        "space://bluetooth@11.1.0",
        "space://bluetooth@11.1.0/bootloader-guide/02-format",
        "sym://zigbee-api/sl_zigbee_init",
        "sym://zigbee-api/sl::Radio::init",
        "sym://platform-api/CMU_ClockEnable?chip=efr32mg24",
    ] {
        assert_eq!(parse(address).unwrap().to_string(), address);
    }
}

#[test]
fn percent_sign_in_an_anchor_round_trips() {
    let address = "leaf://a/b#100%2541";
    let reference = parse(address).unwrap();
    assert!(matches!(&reference, Ref::Leaf { anchor: Some(anchor), .. } if anchor == "100%41"));
    assert_eq!(reference.to_string(), address);
}

#[test]
fn a_trailing_slash_means_no_page() {
    assert_eq!(parse("leaf://a/").unwrap(), parse("leaf://a").unwrap());
    assert_eq!(parse("space://s/a/").unwrap(), parse("space://s/a").unwrap());
    assert_eq!(parse("space://s/").unwrap(), parse("space://s").unwrap());
}

#[test]
fn other_links_are_not_internal() {
    for address in ["./02-format.md#header", "https://docs.silabs.com/", "#header", ""] {
        assert_eq!(parse(address), Err(AddressError::NotInternal), "{address}");
    }
}

#[test]
fn bad_addresses_say_what_is_wrong() {
    for (address, message) in [
        ("leaf:bootloader-guide", "leaf://"),
        ("sym:zigbee-api/f", "sym://"),
        ("leaf://", "id"),
        ("leaf://Bootloader", "lowercase"),
        ("leaf://a/../b", "page"),
        ("leaf://a//b", "page"),
        ("leaf://a#", "after #"),
        ("leaf://a?chip=x", "?chip"),
        ("space://s@latest/a", "latest"),
        ("space://s@/a", "version"),
        ("space://s#x", "docleaf is needed"),
        ("sym://a", "symbol"),
        ("sym://a/", "symbol"),
        ("sym://a/f#x", "symbol"),
        ("sym://a/f?chips=x", "chips"),
        ("sym://a/f?chip=", "id"),
    ] {
        let error = parse(address).expect_err(address).to_string();
        assert!(error.contains(message), "{address}: {error}");
    }
}

#[test]
fn percent_encoded_anchors_are_decoded() {
    assert_eq!(parse("leaf://a/b#c%C3%A0i").unwrap(), parse("leaf://a/b#cài").unwrap());
    assert_eq!(parse("space://s/a#c%C3%A0i").unwrap(), parse("space://s/a#cài").unwrap());
    for address in ["leaf://a#b c", "leaf://a#%FF", "leaf://a#"] {
        assert_eq!(parse(address), Err(AddressError::BadAnchor), "{address}");
    }
}

#[test]
fn names_with_special_characters_round_trip() {
    let leaf = Id::new("a").unwrap();
    for name in ["operator bool", "operator/", "operator%", "a#b?c", "f%2F", "operator()", "à"] {
        let sym = Ref::Sym { leaf: leaf.clone(), name: name.into(), chip: None };
        let anchor = Ref::Leaf { leaf: leaf.clone(), page: None, anchor: Some(name.to_owned()) };
        for reference in [sym, anchor] {
            let address = reference.to_string();
            assert_eq!(parse(&address), Ok(reference), "{address}");
            assert!(!address.contains(' '), "{address}");
        }
    }
    assert_eq!(parse("sym://a/f%FF"), Err(AddressError::BadSymbol));
}
