use lash::harness::plan;

#[test]
fn string_tables_and_callbacks_in_the_isolated_guest() {
    // Exercise the single-permit guest sequentially.
    for (source, expected) in [
        ("'ábc'.translate(str.maketrans('ábc','bca'))", "'bca'"),
        (
            "s='abc'; s.translate(s.maketrans({'a':'xy', 98:None, 'c':65}))",
            "'xyA'",
        ),
        ("'abba'.translate(str.maketrans('aa', 'yz', 'b'))", "'zz'"),
        ("list(map(str.lower, ['ABC','DEF']))", "['abc', 'def']"),
        ("''.join(filter(str.isdigit, 'x8-4'))", "'84'"),
        ("d={'x':3,'y':1}; sorted(['x','y'],key=d.get)", "['y', 'x']"),
        ("s='abc'; not s.isdigit, not s.isdigit()", "(False, True)"),
        ("xs=[1,2,3]; del xs[1:]; xs", "[1]"),
        ("dict.popitem({'green': 4})", "('green', 4)"),
        (
            "def drop(dict):\n    del dict[0]\n    return dict\ndrop({0:1, 2:3})",
            "{2: 3}",
        ),
        (
            "b'xy'.translate(bytes.maketrans(b'x', b'z')) == b'zy'",
            "True",
        ),
    ] {
        let reply = plan(&format!("/python literal\n{source}"));
        assert_eq!(reply.route, "python", "{source}");
        assert_eq!(reply.answer.as_deref(), Some(expected), "{source}");
    }
    for source in [
        "try:\n    'x'.translate([])\nexcept:\n    pass\n42",
        "str.maketrans('abc','d')",
        "str.maketrans({'ab':'x'})",
        "'x'.translate({120:[]})",
        "list(map(str.strip,[b'x']))",
    ] {
        assert_eq!(
            plan(&format!("/python literal\n{source}")).route,
            "python-error",
            "{source}"
        );
    }
}
