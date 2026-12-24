mod support;

use support::{Checkout, Run};

fn docleaf(id: &str, rest: &str) -> String {
    format!(
        "schema: 1\nid: {id}\nversion: '1.0'\ntitle: T\nowner: team-docs\nsources: [{{ type: markdown, path: docs }}]\n{rest}"
    )
}

fn docspace(id: &str, uses: &str, docleafs: &[&str]) -> String {
    let nav: String =
        docleafs.iter().map(|id| format!("  - {{ leaf: {id}, version: '1.0' }}\n")).collect();
    format!("schema: 1\nid: {id}\nversion: '2.0'\nowner: team-docs\nuses: {uses}\nnav:\n{nav}")
}

fn check(files: &[(&str, &str)], args: &[&str]) -> Run {
    Checkout::without_git(files).docs(&[&["check"], args].concat())
}

#[track_caller]
fn assert_run(run: &Run, code: i32, stderr: &str, stdout: &str) {
    assert_eq!(run.stderr, stderr);
    assert_eq!((run.stdout.as_str(), run.code), (stdout, Some(code)));
}

#[test]
fn correct_links_pass_without_git() {
    let run = check(
        &[
            ("a/docleaf.yaml", &docleaf("guide", "")),
            (
                "a/docs/p.md",
                "# P\n\n[a](q.md#more) [b](leaf://other) [c](leaf://other/old#x) [d](space://zigbee) [e](#p)",
            ),
            ("a/docs/q.md", "# Q\n\n## More\n"),
            ("b/docleaf.yaml", &docleaf("other", "aliases: { old: new }\n")),
            ("b/docs/new.md", "# X\n"),
            ("zigbee/docspace.yaml", &docspace("zigbee", "{}", &["guide", "other"])),
        ],
        &[],
    );
    assert_run(&run, 0, "", "Checked 2 docleafs: 0 errors, 0 warnings\n");
}

#[test]
fn broken_links_inside_a_docleaf_are_reported_in_order_with_other_problems() {
    let run = check(
        &[
            ("docleaf.yaml", &docleaf("guide", "")),
            (
                "docs/a.md",
                "# A\n\n[1](b.md#mroe)\n\n3. x\n\n[2](c.md) [3](leaf://guide/bb)\n\n[4](leaf:b)\n",
            ),
            ("docs/b.md", "# B\n\n## More\n\n[5](#nothing)\n"),
        ],
        &[],
    );
    assert_run(
        &run,
        1,
        "error: anchor \"mroe\" does not exist in leaf://guide/b\n  --> docs/a.md:3\n  help: did you mean \"more\"?\n\
         warning: the list starts at 3 but is shown from 1\n  --> docs/a.md:5\n\
         error: page \"c\" does not exist in leaf://guide\n  --> docs/a.md:7\n\
         error: page \"bb\" does not exist in leaf://guide\n  --> docs/a.md:7\n  help: did you mean \"b\"?\n\
         error: \"leaf:b\": write leaf:// with two slashes\n  --> docs/a.md:9\n\
         error: anchor \"nothing\" does not exist in leaf://guide/b\n  --> docs/b.md:5\n",
        "Checked 1 docleaf: 5 errors, 1 warning\n",
    );
}

#[test]
fn link_that_misses_the_chip_is_an_error() {
    let config = "schema: 1\nid: guide\nversion: '1.0'\ntitle: T\nowner: team-docs\nsources:\n  - { type: markdown, path: mg24, chip: efr32mg24 }\n  - { type: markdown, path: mg26, chip: efr32mg26 }\n";
    let run = check(
        &[
            ("docleaf.yaml", config),
            ("mg24/network.md", "# N\n\n[a](leaf://guide/network) [b](network.md)\n"),
            ("mg26/network.md", "# N\n\n[a](leaf://guide/efr32mg24/network)\n"),
        ],
        &[],
    );
    assert_run(
        &run,
        1,
        "error: page \"network\" does not exist in leaf://guide\n  --> mg24/network.md:3\n  help: did you mean \"efr32mg24/network\" or \"efr32mg26/network\"?\n",
        "Checked 1 docleaf: 1 error, 0 warnings\n",
    );
}

#[test]
fn problems_that_depend_on_the_docspace_name_it() {
    let files = [
        ("a/docleaf.yaml", &*docleaf("guide", "")),
        ("a/docs/p.md", "# P\n\n[a](leaf://other)\n[b](leaf://nothing)\n"),
        ("b/docleaf.yaml", &docleaf("other", "")),
        ("b/docs/p.md", "# P\n"),
        ("s/btmesh/docspace.yaml", &docspace("btmesh", "{}", &["guide"])),
        ("s/matter/docspace.yaml", &docspace("matter", "{}", &["guide"])),
        ("s/openthread/docspace.yaml", &docspace("openthread", "{ zigbee: '2.0' }", &["guide"])),
        ("s/zigbee/docspace.yaml", &docspace("zigbee", "{}", &["guide", "other"])),
    ];
    let not_found = |name: &str| {
        format!(
            "docleaf \"{name}\" is not in the docspace being read, in its uses or in a primary docspace"
        )
    };
    let other = not_found("other");
    let nothing = format!(
        "error: {}\n  --> a/docs/p.md:4\n  help: docleafs and docspaces are looked up in \".\", use --root to choose another directory\n",
        not_found("nothing")
    );
    let help = "help: add it to a docspace, or set primary_docspace in b/docleaf.yaml";
    let run = check(&files, &["a"]);
    assert_run(
        &run,
        1,
        &format!(
            "error: {other} (when read in btmesh and matter)\n  --> a/docs/p.md:3\n  {help}\n{nothing}"
        ),
        "Checked 1 docleaf: 2 errors, 0 warnings\n",
    );
    let run = check(&files, &["s/btmesh"]);
    assert_run(
        &run,
        1,
        &format!("error: {other}\n  --> a/docs/p.md:3\n  {help}\n{nothing}"),
        "Checked 1 docleaf: 2 errors, 0 warnings\n",
    );
    let run = check(&files, &["s/zigbee/docspace.yaml"]);
    assert_run(&run, 1, &nothing, "Checked 2 docleafs: 1 error, 0 warnings\n");
}

#[test]
fn only_the_chosen_docleaf_is_checked() {
    let files = [
        ("a/docleaf.yaml", &*docleaf("guide", "")),
        ("a/docs/p.md", "# P\n\n[a](leaf://other/p)\n"),
        ("b/docleaf.yaml", &docleaf("other", "primary_docspace: zigbee\n")),
        ("b/docs/p.md", "# P\n\n[a](missing.md)\n"),
        ("zigbee/docspace.yaml", &docspace("zigbee", "{}", &["other"])),
    ];
    let summary = "Checked 1 docleaf: 0 errors, 0 warnings\n";
    for path in ["a", "a/docleaf.yaml", "./a/"] {
        assert_run(&check(&files, &[path]), 0, "", summary);
    }
    assert_eq!(check(&files, &[]).code, Some(1));
}

#[test]
fn places_start_with_the_root_as_written() {
    let files = [
        ("all/a/docleaf.yaml", &*docleaf("guide", "")),
        ("all/a/docs/p.md", "# P\n\n[a](missing.md)\n"),
    ];
    for args in [&["--root", "all"][..], &["all/a", "--root", "all/"], &["all/a"]] {
        let run = check(&files, args);
        assert!(run.stderr.contains("--> all/a/docs/p.md:3\n"), "{args:?}: {}", run.stderr);
    }
}

#[test]
fn problems_in_the_yaml_files_are_all_reported() {
    let run = check(
        &[
            ("a/docleaf.yaml", &docleaf("guide", "aliases: { old: missing }\n")),
            ("a/docs/p.md", "# P\n\n[a](leaf://other)\n[b](space://matter)\n"),
            ("b/docleaf.yaml", &docleaf("guide", "")),
            ("b/docs/p.md", "# P\n\n[a](missing.md)\n"),
            (
                "c/docleaf.yaml",
                &docleaf("empty", "").replace("[{ type: markdown, path: docs }]", "[]"),
            ),
            (
                "y/docspace.yaml",
                &docspace("thread", "{ matter: '2.0', zigbee: '1.0' }", &["guide", "gone"]),
            ),
            ("z1/docspace.yaml", &docspace("zigbee", "{}", &["guide"]).replace("1.0", "0.9")),
            ("z2/docspace.yaml", &docspace("zigbee", "{}", &["guide"])),
        ],
        &[],
    );
    assert_run(
        &run,
        1,
        "error: docleaf id \"guide\" is already used by a/docleaf.yaml\n  --> b/docleaf.yaml\n\
         error: the docleaf has no sources\n  --> c/docleaf.yaml\n\
         error: docspace \"matter\" in uses was not found in \".\"\n  --> y/docspace.yaml\n\
         error: uses has docspace \"zigbee\" 1.0, but z1/docspace.yaml is version 2.0\n  --> y/docspace.yaml\n\
         error: docleaf \"gone\" in the menu was not found in \".\"\n  --> y/docspace.yaml\n\
         error: the menu has docleaf \"guide\" 0.9, but a/docleaf.yaml is version 1.0\n  --> z1/docspace.yaml\n\
         error: docspace id \"zigbee\" is already used by z1/docspace.yaml\n  --> z2/docspace.yaml\n\
         error: alias old points to missing, which does not exist\n  --> a/docleaf.yaml\n\
         error: cannot check leaf://other: the uses in y/docspace.yaml have errors (when read in thread)\n  --> a/docs/p.md:3\n  help: fix the errors in y/docspace.yaml first\n\
         error: docleaf \"other\" is not in the docspace being read, in its uses or in a primary docspace (when read in zigbee)\n  --> a/docs/p.md:3\n  help: docleafs and docspaces are looked up in \".\", use --root to choose another directory\n\
         error: cannot check space://matter: the uses in y/docspace.yaml have errors (when read in thread)\n  --> a/docs/p.md:4\n  help: fix the errors in y/docspace.yaml first\n\
         error: docspace \"matter\" does not exist (when read in zigbee)\n  --> a/docs/p.md:4\n  help: docleafs and docspaces are looked up in \".\", use --root to choose another directory\n\
         error: page \"missing\" does not exist in leaf://guide\n  --> b/docs/p.md:3\n",
        "Checked 2 docleafs: 13 errors, 0 warnings\n",
    );
}

#[test]
fn primary_docspace_that_does_not_exist_is_named() {
    let run = check(
        &[
            ("a/docleaf.yaml", &docleaf("guide", "")),
            ("a/docs/p.md", "# P\n\n[a](leaf://other)\n"),
            ("b/docleaf.yaml", &docleaf("other", "primary_docspace: matter\n")),
            ("b/docs/p.md", "# P\n"),
        ],
        &["a"],
    );
    assert_run(
        &run,
        1,
        "error: docleaf \"other\" has the primary docspace \"matter\", which does not exist\n  --> a/docs/p.md:3\n  help: docleafs and docspaces are looked up in \".\", use --root to choose another directory\n",
        "Checked 1 docleaf: 1 error, 0 warnings\n",
    );
}

#[test]
fn links_to_content_that_cannot_be_read_are_not_called_missing() {
    let files = [
        ("a/docleaf.yaml", &*docleaf("guide", "")),
        (
            "a/docs/p.md",
            "# P\n\n[a](sym://api/start)\n[b](leaf://other/Bad)\n[c](leaf://other/p)\n[d](leaf://gone)\n",
        ),
        ("b/docleaf.yaml", &docleaf("other", "")),
        ("b/docs/p.md", "# P\n"),
        ("b/docs/Bad.MD", "# Bad\n"),
        ("c/docleaf.yaml", &docleaf("api", "").replace("markdown", "doxygen")),
        ("zigbee/docspace.yaml", &docspace("zigbee", "{}", &["guide", "other", "api", "gone"])),
    ];
    let run = check(&files, &["a"]);
    assert_run(
        &run,
        1,
        "error: docleaf \"gone\" in the menu was not found in \".\"\n  --> zigbee/docspace.yaml\n\
         error: cannot check sym://api/start: docleaf \"api\" has errors\n  --> a/docs/p.md:3\n  help: fix the errors in c/docleaf.yaml and its sources first\n\
         error: cannot check leaf://other/Bad: docleaf \"other\" has errors\n  --> a/docs/p.md:4\n  help: fix the errors in b/docleaf.yaml and its sources first\n\
         error: cannot check leaf://gone: docleaf \"gone\" was not found in \".\"\n  --> a/docs/p.md:6\n",
        "Checked 1 docleaf: 4 errors, 0 warnings\n",
    );
}

#[test]
fn warnings_do_not_fail_the_check() {
    let run = check(
        &[
            ("docleaf.yaml", &docleaf("guide", "")),
            ("docs/p.md", "# P\n\n[x](https://docs.silabs.com/zigbee/9.1.0/boot/a)\n"),
        ],
        &[],
    );
    assert_eq!(
        (run.code, run.stdout.as_str()),
        (Some(0), "Checked 1 docleaf: 0 errors, 1 warning\n")
    );
    assert!(run.stderr.starts_with("warning: "), "{}", run.stderr);
}

#[test]
fn hidden_directories_are_not_searched() {
    let run = check(
        &[
            ("docleaf.yaml", &docleaf("guide", "")),
            ("docs/p.md", "# P\n"),
            (".cache/copy/docleaf.yaml", &docleaf("guide", "")),
        ],
        &[],
    );
    assert_run(&run, 0, "", "Checked 1 docleaf: 0 errors, 0 warnings\n");
}

#[test]
fn wrong_arguments_exit_with_2() {
    let files = [
        ("all/docleaf.yaml", &*docleaf("guide", "")),
        ("all/docs/p.md", "# P\n"),
        ("empty/readme.txt", ""),
    ];
    for (args, message) in [
        (&["missing"][..], "error: cannot read missing: "),
        (&["--root", "missing"], "error: cannot read missing: "),
        (&["empty", "--root", "all"], "error: empty is not inside the root all\n"),
        (&["empty"], "error: empty has no docleaf.yaml or docspace.yaml\n"),
        (&["all/docs"], "error: all/docs has no docleaf.yaml or docspace.yaml\n"),
        (&["--unknown"], "error: unexpected argument"),
    ] {
        let run = check(&files, args);
        assert_eq!((run.code, run.stdout.as_str()), (Some(2), ""), "{args:?}");
        assert!(run.stderr.starts_with(message), "{args:?}: {}", run.stderr);
    }
}

#[test]
fn links_that_need_a_wrong_uses_entry_are_reported() {
    let files = [
        ("a/docleaf.yaml", &*docleaf("guide", "")),
        ("a/docs/p.md", "# P\n\n[a](leaf://typo)\n[b](space://bluetooth/api)\n[c](#p)\n"),
        (
            "s/bluetooth/docspace.yaml",
            &docspace("bluetooth", "{}", &[]).replace("nav:\n", "nav: []\n"),
        ),
        ("s/zigbee/docspace.yaml", &docspace("zigbee", "{ bluetooth: '1.0' }", &["guide"])),
    ];
    let help = "help: fix the errors in s/zigbee/docspace.yaml first";
    let run = check(&files, &["a"]);
    assert_run(
        &run,
        1,
        &format!(
            "error: uses has docspace \"bluetooth\" 1.0, but s/bluetooth/docspace.yaml is version 2.0\n  --> s/zigbee/docspace.yaml\n\
             error: cannot check leaf://typo: the uses in s/zigbee/docspace.yaml have errors\n  --> a/docs/p.md:3\n  {help}\n\
             error: cannot check space://bluetooth/api: the uses in s/zigbee/docspace.yaml have errors\n  --> a/docs/p.md:4\n  {help}\n"
        ),
        "Checked 1 docleaf: 3 errors, 0 warnings\n",
    );
}

#[test]
fn yaml_files_with_errors_are_not_called_missing() {
    let run = check(
        &[
            ("a/docleaf.yaml", &docleaf("guide", "")),
            ("a/docs/p.md", "# P\n\n[a](leaf://other/p)\n[b](leaf://alone)\n[c](space://matter)\n"),
            ("b/docleaf.yaml", &docleaf("other", "extra: 1\n")),
            ("c/docleaf.yaml", &docleaf("alone", "extra: 1\n")),
            ("s/docspace.yaml", &docspace("matter", "{}", &["guide"]).replace("owner", "extra")),
            ("t/docspace.yaml", &docspace("zigbee", "{}", &["guide", "other"])),
        ],
        &["a"],
    );
    let own: Vec<_> = run.stderr.split("error: ").filter(|e| e.contains("a/docs/p.md")).collect();
    let expected = |link: &str, kind: &str, id: &str, line: u32, file: &str| {
        format!(
            "cannot check {link}: {kind} \"{id}\" has errors\n  --> a/docs/p.md:{line}\n  help: fix the errors in {file} first\n"
        )
    };
    assert_eq!(
        own,
        [
            expected("leaf://other/p", "docleaf", "other", 3, "b/docleaf.yaml"),
            expected("leaf://alone", "docleaf", "alone", 4, "c/docleaf.yaml"),
            expected("space://matter", "docspace", "matter", 5, "s/docspace.yaml"),
        ]
    );
    assert!(!run.stderr.contains("not found"), "{}", run.stderr);
    assert_eq!(run.stdout, "Checked 1 docleaf: 6 errors, 0 warnings\n");
}

#[test]
fn names_that_differ_only_in_case_say_which_docleaf() {
    let run = check(
        &[
            (
                "a/docleaf.yaml",
                &docleaf("guide", "")
                    .replace("path: docs }", "path: docs }, { type: markdown, path: more }"),
            ),
            ("a/docs/p.md", "# P\n"),
            ("a/more/P.md", "# P\n"),
        ],
        &[],
    );
    assert!(run.stderr.contains("differ only in case\n  --> a/docleaf.yaml\n"), "{}", run.stderr);
}

#[test]
fn primary_docspace_that_cannot_be_confirmed_is_a_warning() {
    let files = [
        ("a/docleaf.yaml", &*docleaf("guide", "primary_docspace: matter\n")),
        ("a/docs/p.md", "# P\n"),
        ("b/docleaf.yaml", &docleaf("other", "primary_docspace: zigbee\n")),
        ("b/docs/p.md", "# P\n"),
        ("c/docleaf.yaml", &docleaf("api", "primary_docspace: zigbee\n")),
        ("c/docs/p.md", "# P\n"),
        ("zigbee/docspace.yaml", &docspace("zigbee", "{}", &["api"])),
    ];
    assert_run(
        &check(&files, &[]),
        0,
        "warning: primary docspace \"matter\" was not found in \".\"\n  --> a/docleaf.yaml\n\
         warning: primary docspace \"zigbee\" does not contain this docleaf\n  --> b/docleaf.yaml\n",
        "Checked 3 docleafs: 0 errors, 2 warnings\n",
    );
    assert_run(&check(&files, &["c"]), 0, "", "Checked 1 docleaf: 0 errors, 0 warnings\n");
}

#[test]
fn help_names_the_docspace_file_that_has_the_error() {
    let files = [
        ("a/docleaf.yaml", &*docleaf("guide", "")),
        ("a/docs/p.md", "# P\n\n[a](leaf://typo)\n[b](space://bluetooth)\n"),
        ("s/bluetooth/docspace.yaml", &(docspace("bluetooth", "{}", &["guide"]) + "extra: 1\n")),
        ("s/zigbee/docspace.yaml", &docspace("zigbee", "{ bluetooth: '2.0' }", &["guide"])),
    ];
    let run = check(&files, &["a"]);
    for (link, line) in [("leaf://typo", 3), ("space://bluetooth", 4)] {
        let expected = format!(
            "error: cannot check {link}: docspace \"bluetooth\" has errors\n  --> a/docs/p.md:{line}\n  help: fix the errors in s/bluetooth/docspace.yaml first\n"
        );
        assert!(run.stderr.contains(&expected), "{}", run.stderr);
    }
    assert!(!run.stderr.contains("s/zigbee/docspace.yaml"), "{}", run.stderr);
}
