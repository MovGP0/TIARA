use super::*;

#[test]
fn the_count_is_what_the_table_holds() {
    assert_eq!(IMPORTS.len(), IMPORT_COUNT);
}

#[test]
fn the_table_is_sorted_so_it_can_be_searched() {
    assert!(IMPORTS.windows(2).all(|pair| pair[0] < pair[1]));
}

#[test]
fn an_entry_point_can_be_looked_for_by_name() {
    assert!(binds("SSL_CTX_new"));
    assert!(!binds("NoSuchFunction"));
}

#[test]
fn everything_bound_twice_is_bound_at_all() {
    for name in LOOKED_UP_TWICE {
        assert!(binds(name), "{name}");
    }
}

#[test]
fn ten_entry_points_are_bound_twice_over() {
    // Nothing is gained by the second lookup.
    assert_eq!(LOOKED_UP_TWICE.len(), 10);
}

#[test]
fn the_library_is_of_the_older_line() {
    for name in OLD_LIBRARY_MARKS {
        assert!(binds(name), "{name}");
    }
}

#[test]
fn and_certainly_not_the_newer_one() {
    // The two sets do not overlap, so having all of one and none of the
    // other settles it rather than suggesting it.
    for name in NEW_LIBRARY_MARKS {
        assert!(!binds(name), "{name}");
    }
    for name in NEW_LIBRARY_MARKS {
        assert!(!OLD_LIBRARY_MARKS.contains(&name), "{name}");
    }
}

#[test]
fn the_high_level_envelope_is_the_largest_part_of_what_it_uses() {
    let largest = families(1);

    assert_eq!(largest[0].0, "EVP");
    assert!(largest[0].1 > 200);
}

#[test]
fn and_the_connection_layer_is_far_smaller_than_the_cryptography() {
    let counted = families(8);
    let envelope = counted
        .iter()
        .find(|(name, _)| *name == "EVP")
        .map(|(_, seen)| *seen)
        .expect("listed");
    let connection = counted
        .iter()
        .find(|(name, _)| *name == "SSL")
        .map(|(_, seen)| *seen)
        .expect("listed");

    assert!(envelope > connection * 4);
}

#[test]
fn every_way_of_starting_a_connection_is_a_method() {
    for name in PROTOCOL_METHODS {
        assert!(name.ends_with("method"), "{name}");
        assert!(binds(name), "{name}");
    }
}

#[test]
fn each_protocol_comes_in_three_forms() {
    // One that will do either end, one for each end.
    for protocol in protocols() {
        let forms = PROTOCOL_METHODS
            .iter()
            .filter(|name| {
                **name == format!("{protocol}_method")
                    || **name == format!("{protocol}_client_method")
                    || **name == format!("{protocol}_server_method")
            })
            .count();

        assert_eq!(forms, 3, "{protocol}");
    }
}

#[test]
fn it_binds_protocols_that_were_already_broken() {
    // Version two of the protocol, which the later library removed
    // outright.
    let unsafe_ones = unsafe_protocols();

    assert!(unsafe_ones.contains(&"SSLv2"));
    assert!(unsafe_ones.contains(&"SSLv3"));
}

#[test]
fn the_newest_it_can_speak_is_the_one_before_the_current() {
    assert!(binds("TLSv1_2_method"));
    assert!(!binds("TLSv1_3_method"));
}

#[test]
fn it_reaches_for_an_entry_point_that_says_old_in_its_own_name() {
    assert!(binds("_ossl_old_des_set_key"));
}

#[test]
fn it_binds_both_directions_of_the_encoding() {
    // Reading a structure from its bytes and writing it back.
    assert!(!family("d2i_").is_empty());
    assert!(!family("i2d_").is_empty());
    assert_eq!(family("d2i_").len(), family("i2d_").len());
}

#[test]
fn no_name_is_listed_twice_in_the_table() {
    let mut names = IMPORTS.to_vec();
    let before = names.len();
    names.sort_unstable();
    names.dedup();

    assert_eq!(names.len(), before);
}
