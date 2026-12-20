#[test]
fn remap_persists() -> lazykeymap::Result<()> {
    let board = lazykeymap::MemoryBoard::from_definition(include_str!("fixtures/mini.json"))?
        .locked(&[(0, 0), (0, 1)]);
    let mut app = lazykeymap::App::new(board.open()?, lazykeymap::TestScreen::new(60, 16));
    assert!(app.screen().text().contains("locked"));
    assert!(app.screen().text().contains('▌'));
    assert!(app.screen().text().contains("NO"));
    assert!(!app.screen().text().contains("Hid"));
    // vial-qmk takes a plain keycode on a locked board. No unlock.
    app.handle(lazykeymap::Event::Char('/'))?;
    app.handle(lazykeymap::Event::Char('e'))?;
    app.handle(lazykeymap::Event::Char('s'))?;
    app.handle(lazykeymap::Event::Char('c'))?;
    app.handle(lazykeymap::Event::Confirm)?;
    assert!(app.screen().text().contains("1 unsaved"));
    app.handle(lazykeymap::Event::Char(':'))?;
    app.handle(lazykeymap::Event::Char('w'))?;
    app.handle(lazykeymap::Event::Confirm)?;
    assert!(!app.screen().text().contains("hold "));
    assert!(!app.screen().text().contains("unsaved"));
    assert!(app.screen().text().contains('▌'));
    assert!(app.screen().text().contains("Esc"));
    drop(app);
    let app = lazykeymap::App::new(board.open()?, lazykeymap::TestScreen::new(60, 16));
    assert!(app.screen().text().contains('▌'));
    assert!(app.screen().text().contains("Esc"));
    Ok(())
}

#[test]
fn hold_marks_the_unlock_keys_on_a_full_board() -> lazykeymap::Result<()> {
    let amber = "48;2;224;175;104";
    let board = lazykeymap::MemoryBoard::from_definition(include_str!("fixtures/corne.json"))?
        .locked(&[(0, 0), (0, 1)]);
    let mut app = lazykeymap::App::new(board.open()?, lazykeymap::TestScreen::new(60, 16));
    assert!(!app.screen().text().contains(amber));
    for event in [
        lazykeymap::Event::Char('/'),
        lazykeymap::Event::Char('b'),
        lazykeymap::Event::Char('o'),
        lazykeymap::Event::Char('o'),
        lazykeymap::Event::Char('t'),
        lazykeymap::Event::Confirm,
        lazykeymap::Event::Char(':'),
        lazykeymap::Event::Char('w'),
        lazykeymap::Event::Confirm,
    ] {
        app.handle(event)?;
    }
    // Amber key faces, not the UNLOCK badge on the status bar.
    let amber_keys = |text: &str| {
        text.lines()
            .any(|line| line.contains(amber) && !line.contains("UNLOCK"))
    };
    let text = app.screen().text();
    assert!(text.contains("hold 0,0+0,1"), "{text}");
    assert!(amber_keys(text), "{text}");
    app.handle(lazykeymap::Event::Tick)?;
    assert!(!amber_keys(app.screen().text()));
    Ok(())
}

#[test]
fn pick_when_two() -> lazykeymap::Result<()> {
    let alpha = lazykeymap::MemoryBoard::from_definition(include_str!("fixtures/mini.json"))?
        .named("alpha");
    let beta = lazykeymap::MemoryBoard::from_definition(include_str!("fixtures/other.json"))?
        .named("beta");
    let mut app = lazykeymap::App::new(
        lazykeymap::MemoryBoard::choose(&[alpha, beta])?,
        lazykeymap::TestScreen::new(40, 12),
    );
    // The cursor's card starts with the accent bar.
    let on = |app: &lazykeymap::App<lazykeymap::TestScreen>, name: &str| {
        let mut text = String::new();
        let mut chars = app.screen().text().chars();
        while let Some(ch) = chars.next() {
            if ch == '\u{1b}' {
                chars.by_ref().find(|c| *c == 'm');
            } else {
                text.push(ch);
            }
        }
        text.contains(&format!("▌ {name}"))
    };
    assert!(app.screen().text().contains("choose"));
    assert!(on(&app, "alpha"));
    app.handle(lazykeymap::Event::Char('j'))?;
    assert!(on(&app, "beta"));
    app.handle(lazykeymap::Event::Left)?;
    assert!(on(&app, "alpha"));
    app.handle(lazykeymap::Event::Right)?;
    assert!(on(&app, "beta"));
    app.handle(lazykeymap::Event::Confirm)?;
    assert!(app.screen().text().contains("layer 0/"));
    assert!(app.screen().text().contains("beta"));
    Ok(())
}

#[test]
fn pick_lists_wired_and_bluetooth_apart() -> lazykeymap::Result<()> {
    let wired = lazykeymap::MemoryBoard::from_definition(include_str!("fixtures/mini.json"))?
        .named("alpha");
    let air = lazykeymap::MemoryBoard::from_definition(include_str!("fixtures/other.json"))?
        .named("beta")
        .bluetooth();
    let mut app = lazykeymap::App::new(
        lazykeymap::MemoryBoard::choose(&[wired, air])?,
        lazykeymap::TestScreen::new(40, 14),
    );
    let text = app.screen().text().to_string();
    let at = |word: &str| text.find(word).unwrap_or_else(|| panic!("{word}: {text}"));
    assert!(at("Wired") < at("alpha"), "{text}");
    assert!(at("alpha") < at("Bluetooth"), "{text}");
    assert!(at("Bluetooth") < at("beta"), "{text}");
    // The headings are not stops: one step goes from the wired board to the Bluetooth one.
    app.handle(lazykeymap::Event::Down)?;
    app.handle(lazykeymap::Event::Confirm)?;
    assert!(
        app.screen().text().contains("beta"),
        "{}",
        app.screen().text()
    );
    Ok(())
}

#[test]
fn pick_heads_wired_keyboards_once() -> lazykeymap::Result<()> {
    let alpha = lazykeymap::MemoryBoard::from_definition(include_str!("fixtures/mini.json"))?
        .named("alpha");
    let beta = lazykeymap::MemoryBoard::from_definition(include_str!("fixtures/other.json"))?
        .named("beta");
    let app = lazykeymap::App::new(
        lazykeymap::MemoryBoard::choose(&[alpha, beta])?,
        lazykeymap::TestScreen::new(40, 12),
    );
    let text = app.screen().text();
    assert_eq!(text.matches("Wired").count(), 1, "{text}");
    assert!(!text.contains("Bluetooth"), "{text}");
    Ok(())
}

#[test]
fn keymap_opens_before_tap_dances_arrive() -> lazykeymap::Result<()> {
    let board =
        lazykeymap::MemoryBoard::from_definition(include_str!("fixtures/mini.json"))?.tap_dances(4);
    let other = lazykeymap::MemoryBoard::from_definition(include_str!("fixtures/mini.json"))?;
    let mut app = lazykeymap::App::new(
        lazykeymap::MemoryBoard::choose(&[board, other])?,
        lazykeymap::TestScreen::new(100, 16),
    );
    // The keymap is on screen while the tap dances are still being read.
    assert_eq!(
        app.handle(lazykeymap::Event::Confirm)?,
        lazykeymap::Step::Working
    );
    let text = app.screen().text();
    assert!(text.contains("layer 0/"), "{text}");
    assert!(text.contains("reading tap dances"), "{text}");
    assert!(text.contains("Tap Dance…"), "{text}");
    // Its tab is there already, and says it is still being read. Edit keys do nothing yet.
    app.handle(lazykeymap::Event::Tab)?;
    app.handle(lazykeymap::Event::Char('x'))?;
    app.handle(lazykeymap::Event::Confirm)?;
    let text = app.screen().text();
    assert!(text.contains("lazykeymap is still reading"), "{text}");
    assert!(text.contains("◌ now tap dances"), "{text}");
    assert_eq!(
        app.handle(lazykeymap::Event::Tick)?,
        lazykeymap::Step::Continue
    );
    let text = app.screen().text();
    assert!(!text.contains("reading"), "{text}");
    assert!(text.contains("tap dance 1/4"), "{text}");
    Ok(())
}

#[test]
fn encoder_writes_clockwise() -> lazykeymap::Result<()> {
    let board = lazykeymap::MemoryBoard::from_definition(include_str!("fixtures/encoder.json"))?;
    let mut app = lazykeymap::App::new(board.open()?, lazykeymap::TestScreen::new(40, 8));
    app.handle(lazykeymap::Event::Char('/'))?;
    app.handle(lazykeymap::Event::Char('a'))?;
    app.handle(lazykeymap::Event::Confirm)?;
    assert!(app.screen().text().contains('▌'));
    assert!(
        app.screen().text().contains("selected A"),
        "{}",
        app.screen().text()
    );
    Ok(())
}

#[test]
fn tick_does_not_repaint() -> lazykeymap::Result<()> {
    let board = lazykeymap::MemoryBoard::from_definition(include_str!("fixtures/mini.json"))?;
    let mut app = lazykeymap::App::new(board.open()?, lazykeymap::TestScreen::new(60, 16));
    let paints = app.screen().paints();
    app.handle(lazykeymap::Event::Tick)?;
    assert_eq!(app.screen().paints(), paints);
    Ok(())
}

#[test]
fn neighbors_keep_a_space() -> lazykeymap::Result<()> {
    let board = lazykeymap::MemoryBoard::from_definition(
        r#"{"matrix":{"rows":1,"cols":2},"layouts":{"keymap":[["0,0","0,1"]]}}"#,
    )?;
    let app = lazykeymap::App::new(board.open()?, lazykeymap::TestScreen::new(40, 8));
    let line = app
        .screen()
        .text()
        .lines()
        .find(|line| line.contains('▌') && line.contains("NO"))
        .expect("selected key");
    assert!(line.contains("48;2;31;31;36"), "{line}");
    assert!(line.contains("\u{1b}[0m "), "{line}");
    assert!(line.contains("NO"), "{line}");
    Ok(())
}

#[test]
fn pulled_row_shares_a_line() -> lazykeymap::Result<()> {
    let board = lazykeymap::MemoryBoard::from_definition(
        r#"{"matrix":{"rows":1,"cols":2},"layouts":{"keymap":[["0,0"],[{"y":-1,"x":1},"0,1"]]}}"#,
    )?;
    let app = lazykeymap::App::new(board.open()?, lazykeymap::TestScreen::new(40, 8));
    let key_lines: Vec<_> = app
        .screen()
        .text()
        .lines()
        .filter(|line| line.contains("NO") && !line.contains("selected "))
        .collect();
    assert_eq!(key_lines.len(), 1, "{}", app.screen().text());
    Ok(())
}

#[test]
fn right_space_stays_on_the_thumb_row() -> lazykeymap::Result<()> {
    // Cornix right Space: top-left is 1u below the thumb row, the key's top is not.
    let board = lazykeymap::MemoryBoard::from_definition(
        r#"{"matrix":{"rows":1,"cols":2},"layouts":{"keymap":[[{"y":3.3},"0,0\n\n\n\n\n\n\n\nRow"],[{"r":-23,"rx":5.005815,"ry":4.741697,"x":2.634185,"y":0.638303},"0,1\n\n\n\n\n\n\n\nSpace"]]}}"#,
    )?;
    let app = lazykeymap::App::new(board.open()?, lazykeymap::TestScreen::new(80, 16));
    let text = app.screen().text();
    assert!(
        text.lines()
            .any(|line| line.contains("Space") && line.contains("Row")),
        "{text}"
    );
    Ok(())
}

#[test]
fn tap_dance_shows_up_in_search() -> lazykeymap::Result<()> {
    let board = lazykeymap::MemoryBoard::from_definition(
        r#"{"matrix":{"rows":1,"cols":1},"layouts":{"keymap":[["0,0"]]}}"#,
    )?;
    let mut app = lazykeymap::App::new(
        board.tap_dances(32).open()?,
        lazykeymap::TestScreen::new(40, 16),
    );
    app.handle(lazykeymap::Event::Char('/'))?;
    app.handle(lazykeymap::Event::Char('t'))?;
    app.handle(lazykeymap::Event::Char('d'))?;
    assert!(
        app.screen().text().contains("> TD(0)"),
        "{}",
        app.screen().text()
    );
    // Right walks the hits in reading order.
    for _ in 0..25 {
        app.handle(lazykeymap::Event::Right)?;
    }
    assert!(
        app.screen().text().contains("> TD(25)"),
        "{}",
        app.screen().text()
    );
    Ok(())
}

#[test]
fn key_grid_moves_by_what_is_drawn_and_closes_without_esc() -> lazykeymap::Result<()> {
    let board = lazykeymap::MemoryBoard::from_definition(
        r#"{"matrix":{"rows":1,"cols":1},"layouts":{"keymap":[["0,0"]]}}"#,
    )?;
    let mut app = lazykeymap::App::new(board.open()?, lazykeymap::TestScreen::new(100, 24));
    // Where the highlighted hit is drawn: (line, column) of its `>` marker.
    let marker = |app: &lazykeymap::App<lazykeymap::TestScreen>| {
        let mut plain = String::new();
        let mut escape = false;
        for ch in app.screen().text().chars() {
            match ch {
                '\u{1b}' => escape = true,
                'm' if escape => escape = false,
                _ if escape => {}
                _ => plain.push(ch),
            }
        }
        plain
            .lines()
            .enumerate()
            .find_map(|(row, line)| line.find(" > ").map(|at| (row, line[..at].chars().count())))
            .expect("a highlighted hit")
    };
    // The Basic group is a keyboard; the grid is every other group, as ISO/JIS after Tab.
    app.handle(lazykeymap::Event::Char('/'))?;
    app.handle(lazykeymap::Event::Tab)?;
    let start = marker(&app);
    // Down lands right under it, Right right beside it, and back again.
    app.handle(lazykeymap::Event::Down)?;
    let below = marker(&app);
    assert_eq!((below.0, below.1), (start.0 + 1, start.1));
    app.handle(lazykeymap::Event::Up)?;
    app.handle(lazykeymap::Event::Right)?;
    let beside = marker(&app);
    assert!(
        beside.0 == start.0 && beside.1 > start.1,
        "{beside:?} {start:?}"
    );
    // Backspace with nothing typed closes the list, for a keyboard without Esc.
    app.handle(lazykeymap::Event::Backspace)?;
    assert!(!app.screen().text().contains("[Basic]"));
    Ok(())
}

#[test]
fn key_list_previews_the_pick_on_the_key_and_esc_leaves_nothing() -> lazykeymap::Result<()> {
    let board = lazykeymap::MemoryBoard::from_definition(
        r#"{"matrix":{"rows":1,"cols":1},"layouts":{"keymap":[["0,0"]]}}"#,
    )?;
    let mut app = lazykeymap::App::new(board.open()?, lazykeymap::TestScreen::new(100, 24));
    app.handle(lazykeymap::Event::Char('/'))?;
    for ch in "esc".chars() {
        app.handle(lazykeymap::Event::Char(ch))?;
    }
    // Before Enter, the key shows the pick and the status says what changes.
    let text = app.screen().text();
    assert!(text.contains("NO → Esc"), "{text}");
    assert!(text.contains("› esc"), "{text}");
    // Esc drops the preview; nothing was staged.
    app.handle(lazykeymap::Event::Cancel)?;
    let text = app.screen().text();
    assert!(
        text.contains("selected NO") && !text.contains("unsaved"),
        "{text}"
    );
    Ok(())
}

#[test]
fn enter_opens_the_catalog() -> lazykeymap::Result<()> {
    let board = lazykeymap::MemoryBoard::from_definition(
        r#"{"matrix":{"rows":1,"cols":1},"layouts":{"keymap":[["0,0"]]}}"#,
    )?;
    let mut app = lazykeymap::App::new(board.open()?, lazykeymap::TestScreen::new(40, 16));
    app.handle(lazykeymap::Event::Confirm)?;
    let text = app.screen().text();
    assert!(text.contains("[Basic]"), "{text}");
    assert!(text.contains("> NO"), "{text}");
    app.handle(lazykeymap::Event::Down)?;
    app.handle(lazykeymap::Event::Confirm)?;
    assert!(
        app.screen().text().contains("selected TRNS"),
        "{}",
        app.screen().text()
    );
    app.handle(lazykeymap::Event::Confirm)?;
    app.handle(lazykeymap::Event::Char('e'))?;
    app.handle(lazykeymap::Event::Backspace)?;
    let text = app.screen().text();
    assert!(text.contains("[Basic]"), "{text}");
    assert!(text.contains("> Any"), "{text}");
    app.handle(lazykeymap::Event::Char('e'))?;
    app.handle(lazykeymap::Event::Char('s'))?;
    app.handle(lazykeymap::Event::Char('c'))?;
    app.handle(lazykeymap::Event::Confirm)?;
    assert!(
        app.screen().text().contains("selected Esc"),
        "{}",
        app.screen().text()
    );
    Ok(())
}

#[test]
fn arrows_follow_the_drawn_keys() -> lazykeymap::Result<()> {
    let board = lazykeymap::MemoryBoard::from_definition(include_str!("fixtures/corne.json"))?;
    let mut app = lazykeymap::App::new(board.open()?, lazykeymap::TestScreen::new(120, 24));
    let start_row = bracket_row(app.screen().text());
    let start_col = bracket_col(app.screen().text());
    app.handle(lazykeymap::Event::Right)?;
    assert_eq!(bracket_row(app.screen().text()), start_row);
    assert!(bracket_col(app.screen().text()) > start_col);
    app.handle(lazykeymap::Event::Left)?;
    assert_eq!(bracket_col(app.screen().text()), start_col);
    app.handle(lazykeymap::Event::Down)?;
    let mid = bracket_row(app.screen().text());
    assert!(mid > start_row);
    app.handle(lazykeymap::Event::Down)?;
    app.handle(lazykeymap::Event::Down)?;
    let low = bracket_row(app.screen().text());
    assert!(low > mid, "{}", app.screen().text());
    app.handle(lazykeymap::Event::Up)?;
    assert!(bracket_row(app.screen().text()) < low);
    Ok(())
}

fn help_sits_on_the_board(text: &str) -> bool {
    text.lines().any(|line| {
        let Some(prefix) = line.split("╭─ help ").next() else {
            return false;
        };
        line.contains("╭─ help ") && visible_columns(prefix) > 0
    })
}

fn bracket_row(text: &str) -> usize {
    text.lines()
        .position(|line| line.contains('▌'))
        .expect(text)
}

fn bracket_col(text: &str) -> usize {
    let line = text.lines().find(|line| line.contains('▌')).expect(text);
    let prefix = line.split('▌').next().unwrap_or("");
    visible_columns(prefix)
}

fn visible_columns(text: &str) -> usize {
    let mut len = 0usize;
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        if ch == '\u{1b}' {
            for ch in chars.by_ref() {
                if ch == 'm' {
                    break;
                }
            }
        } else {
            len += 1;
        }
    }
    len
}

#[test]
fn layer_key_keeps_its_color() -> lazykeymap::Result<()> {
    let board = lazykeymap::MemoryBoard::from_definition(
        r#"{"matrix":{"rows":1,"cols":3},"layouts":{"keymap":[["0,0","0,1","0,2"]]}}"#,
    )?;
    let mut app =
        lazykeymap::App::new(board.layers(2).open()?, lazykeymap::TestScreen::new(40, 16));
    app.handle(lazykeymap::Event::Char('/'))?;
    for ch in ['m', 'o', '(', '1', ')'] {
        app.handle(lazykeymap::Event::Char(ch))?;
    }
    assert!(
        app.screen().text().contains("> MO(1)"),
        "{}",
        app.screen().text()
    );
    app.handle(lazykeymap::Event::Confirm)?;
    app.handle(lazykeymap::Event::Right)?;
    let text = app.screen().text();
    assert!(
        text.lines()
            .any(|line| line.contains("48;2;36;58;78") && line.contains("MO")),
        "{text}"
    );
    assert!(
        text.lines()
            .any(|line| line.contains("48;2;36;58;78") && line.contains('1')),
        "{text}"
    );
    assert!(text.contains('▌'), "{text}");
    assert!(text.contains("48;2;122;162;247"), "{text}");
    assert!(text.contains("48;2;31;31;36"), "{text}");
    Ok(())
}

#[test]
fn vim_moves_like_arrows_on_corne() -> lazykeymap::Result<()> {
    let board = lazykeymap::MemoryBoard::from_definition(include_str!("fixtures/corne.json"))?;
    let mut app = lazykeymap::App::new(board.open()?, lazykeymap::TestScreen::new(120, 24));
    let start_row = bracket_row(app.screen().text());
    let start_col = bracket_col(app.screen().text());
    app.handle(lazykeymap::Event::Char('l'))?;
    assert_eq!(bracket_row(app.screen().text()), start_row);
    assert!(bracket_col(app.screen().text()) > start_col);
    app.handle(lazykeymap::Event::Char('h'))?;
    assert_eq!(bracket_col(app.screen().text()), start_col);
    app.handle(lazykeymap::Event::Char('j'))?;
    let down = bracket_row(app.screen().text());
    assert!(down > start_row);
    app.handle(lazykeymap::Event::Char('k'))?;
    assert!(bracket_row(app.screen().text()) < down);
    app.handle(lazykeymap::Event::Char('G'))?;
    assert!(bracket_row(app.screen().text()) > start_row);
    app.handle(lazykeymap::Event::Char('g'))?;
    assert_eq!(bracket_row(app.screen().text()), start_row);
    assert_eq!(bracket_col(app.screen().text()), start_col);
    Ok(())
}

#[test]
fn map_typing_x_does_not_open_search() -> lazykeymap::Result<()> {
    let board = lazykeymap::MemoryBoard::from_definition(
        r#"{"matrix":{"rows":1,"cols":1},"layouts":{"keymap":[["0,0"]]}}"#,
    )?;
    let mut app = lazykeymap::App::new(board.open()?, lazykeymap::TestScreen::new(40, 16));
    app.handle(lazykeymap::Event::Char('x'))?;
    let text = app.screen().text();
    assert!(!text.lines().any(|line| line == "search"), "{text}");
    assert!(
        !text.lines().any(|line| line.starts_with("search ")),
        "{text}"
    );
    Ok(())
}

#[test]
fn feature_bits_gate_keys() -> lazykeymap::Result<()> {
    let json = r#"{"matrix":{"rows":1,"cols":1},"layouts":{"keymap":[["0,0"]]}}"#;
    let search = |board: lazykeymap::MemoryBoard, query: &str| -> lazykeymap::Result<String> {
        let mut app = lazykeymap::App::new(board.open()?, lazykeymap::TestScreen::new(40, 16));
        app.handle(lazykeymap::Event::Char('/'))?;
        for ch in query.chars() {
            app.handle(lazykeymap::Event::Char(ch))?;
        }
        Ok(app.screen().text().to_string())
    };
    for query in ["layer lock", "caps word", "repeat"] {
        let off = search(lazykeymap::MemoryBoard::from_definition(json)?, query)?;
        assert!(!off.contains("> "), "{off}");
        let on = search(
            lazykeymap::MemoryBoard::from_definition(json)?.features(0b11, 1),
            query,
        )?;
        assert!(on.contains("> "), "{on}");
    }
    Ok(())
}

#[test]
fn shelves_switch_and_typing_searches() -> lazykeymap::Result<()> {
    let board = lazykeymap::MemoryBoard::from_definition(
        r#"{"matrix":{"rows":1,"cols":1},"layouts":{"keymap":[["0,0"]]}}"#,
    )?;
    let mut app = lazykeymap::App::new(
        board.macros(2).features(0b10, 0).tap_dances(32).open()?,
        lazykeymap::TestScreen::new(40, 16),
    );
    app.handle(lazykeymap::Event::Char('/'))?;
    app.handle(lazykeymap::Event::Tab)?;
    let iso = app.screen().text();
    assert!(iso.contains("[ISO/JIS]"), "{iso}");
    app.handle(lazykeymap::Event::Tab)?;
    let layers = app.screen().text();
    assert!(layers.contains("[Layers]"), "{layers}");
    assert!(layers.contains("> Layer Lock"), "{layers}");
    app.handle(lazykeymap::Event::Tab)?;
    let quantum = app.screen().text();
    assert!(quantum.contains("[Quantum]"), "{quantum}");
    assert!(quantum.contains("> Boot"), "{quantum}");
    for _ in 0..4 {
        app.handle(lazykeymap::Event::BackTab)?;
    }
    let macros = app.screen().text();
    assert!(macros.contains("[Macro]"), "{macros}");
    assert!(macros.contains("> M0"), "{macros}");
    app.handle(lazykeymap::Event::BackTab)?;
    app.handle(lazykeymap::Event::BackTab)?;
    let dance = app.screen().text();
    assert!(dance.contains("[Tap Dance]"), "{dance}");
    assert!(dance.contains("> TD(0)"), "{dance}");
    app.handle(lazykeymap::Event::Char('t'))?;
    app.handle(lazykeymap::Event::Char('d'))?;
    let found = app.screen().text();
    assert!(found.contains("search td"), "{found}");
    assert!(found.contains("> TD(0)"), "{found}");

    let board = lazykeymap::MemoryBoard::from_definition(
        r#"{"matrix":{"rows":1,"cols":1},"layouts":{"keymap":[["0,0"]]}}"#,
    )?;
    let mut app = lazykeymap::App::new(board.open()?, lazykeymap::TestScreen::new(40, 16));
    app.handle(lazykeymap::Event::Char('/'))?;
    app.handle(lazykeymap::Event::BackTab)?;
    app.handle(lazykeymap::Event::BackTab)?;
    app.handle(lazykeymap::Event::BackTab)?;
    let text = app.screen().text();
    assert!(text.contains("[App, Media and Mouse]"), "{text}");
    Ok(())
}

#[test]
fn kc_code_takes_a_basic_key() -> lazykeymap::Result<()> {
    let board = lazykeymap::MemoryBoard::from_definition(
        r#"{"matrix":{"rows":1,"cols":1},"layouts":{"keymap":[["0,0"]]}}"#,
    )?;
    let mut app =
        lazykeymap::App::new(board.layers(3).open()?, lazykeymap::TestScreen::new(40, 16));
    app.handle(lazykeymap::Event::Char('/'))?;
    for ch in "lt1(".chars() {
        app.handle(lazykeymap::Event::Char(ch))?;
    }
    app.handle(lazykeymap::Event::Confirm)?;
    let text = app.screen().text();
    assert!(text.contains("LT1(kc) > [Basic]"), "{text}");
    for ch in "mo(2".chars() {
        app.handle(lazykeymap::Event::Char(ch))?;
    }
    app.handle(lazykeymap::Event::Confirm)?;
    let text = app.screen().text();
    assert!(text.contains("LT1(kc) > search mo(2"), "{text}");
    for _ in 0..4 {
        app.handle(lazykeymap::Event::Backspace)?;
    }
    for ch in "esc".chars() {
        app.handle(lazykeymap::Event::Char(ch))?;
    }
    app.handle(lazykeymap::Event::Confirm)?;
    let text = app.screen().text();
    assert!(text.contains("selected LT1(Esc)"), "{text}");
    Ok(())
}

#[test]
fn slash_opens_search() -> lazykeymap::Result<()> {
    let board = lazykeymap::MemoryBoard::from_definition(
        r#"{"matrix":{"rows":1,"cols":1},"layouts":{"keymap":[["0,0"]]}}"#,
    )?;
    let mut app = lazykeymap::App::new(board.open()?, lazykeymap::TestScreen::new(40, 16));
    app.handle(lazykeymap::Event::Char('/'))?;
    let text = app.screen().text();
    assert!(text.contains("[Basic]"), "{text}");
    Ok(())
}

#[test]
fn help_overlays_bindings() -> lazykeymap::Result<()> {
    let board = lazykeymap::MemoryBoard::from_definition(include_str!("fixtures/corne.json"))?;
    let mut app = lazykeymap::App::new(board.open()?, lazykeymap::TestScreen::new(120, 80));
    app.handle(lazykeymap::Event::Char('?'))?;
    let text = app.screen().text();
    assert!(text.lines().any(|line| line.contains("╭─ help ")), "{text}");
    assert!(help_sits_on_the_board(&text), "{text}");
    assert!(text.contains("layer "), "{text}");
    assert!(text.contains("board · search · choose · hold"), "{text}");
    assert!(text.contains("left"), "{text}");
    assert!(text.contains("assign"), "{text}");
    assert!(text.contains("choose"), "{text}");
    assert!(text.contains("cancel"), "{text}");
    app.handle(lazykeymap::Event::Cancel)?;
    let back = app.screen().text();
    assert!(!back.lines().any(|line| line == "help"), "{back}");
    assert!(back.contains('▌'), "{back}");
    app.handle(lazykeymap::Event::Char('/'))?;
    app.handle(lazykeymap::Event::Char('e'))?;
    app.handle(lazykeymap::Event::Char('?'))?;
    let during = app.screen().text();
    assert!(
        during.lines().any(|line| line.contains("╭─ help ")),
        "{during}"
    );
    assert!(help_sits_on_the_board(&during), "{during}");
    assert!(during.contains("layer "), "{during}");
    assert!(during.contains("assign"), "{during}");
    app.handle(lazykeymap::Event::Cancel)?;
    assert!(app.screen().text().contains("search e"));
    app.handle(lazykeymap::Event::Cancel)?;
    app.handle(lazykeymap::Event::Char('?'))?;
    app.handle(lazykeymap::Event::Char('q'))?;
    let closed = app.screen().text();
    assert!(!closed.lines().any(|line| line == "help"), "{closed}");
    assert!(closed.contains('▌'), "{closed}");
    assert_eq!(
        app.handle(lazykeymap::Event::Char('q'))?,
        lazykeymap::Step::Quit
    );
    Ok(())
}

#[test]
fn q_quits_from_map() -> lazykeymap::Result<()> {
    let board = lazykeymap::MemoryBoard::from_definition(include_str!("fixtures/mini.json"))?;
    let mut app = lazykeymap::App::new(board.open()?, lazykeymap::TestScreen::new(60, 16));
    assert_eq!(
        app.handle(lazykeymap::Event::Char('q'))?,
        lazykeymap::Step::Quit
    );
    Ok(())
}

#[test]
fn q_types_in_search() -> lazykeymap::Result<()> {
    let board = lazykeymap::MemoryBoard::from_definition(
        r#"{"matrix":{"rows":1,"cols":1},"layouts":{"keymap":[["0,0"]]}}"#,
    )?;
    let mut app = lazykeymap::App::new(board.open()?, lazykeymap::TestScreen::new(40, 16));
    app.handle(lazykeymap::Event::Char('/'))?;
    assert_eq!(
        app.handle(lazykeymap::Event::Char('q'))?,
        lazykeymap::Step::Continue
    );
    assert!(app.screen().text().contains("search q"));
    Ok(())
}

#[test]
fn layers_wrap_with_brackets() -> lazykeymap::Result<()> {
    let board =
        lazykeymap::MemoryBoard::from_definition(include_str!("fixtures/mini.json"))?.layers(2);
    let mut app = lazykeymap::App::new(board.open()?, lazykeymap::TestScreen::new(60, 16));
    assert!(app.screen().text().contains("layer 0/"));
    app.handle(lazykeymap::Event::Char(']'))?;
    assert!(app.screen().text().contains("layer 1/"));
    app.handle(lazykeymap::Event::Char('['))?;
    assert!(app.screen().text().contains("layer 0/"));
    Ok(())
}

#[test]
fn ctrl_k_finds_a_key_on_another_layer_and_runs_commands() -> lazykeymap::Result<()> {
    use lazykeymap::Event;
    let board =
        lazykeymap::MemoryBoard::from_definition(include_str!("fixtures/corne.json"))?.layers(2);
    let mut app = lazykeymap::App::new(board.open()?, lazykeymap::TestScreen::new(110, 34));
    // Esc on layer 1, then back to layer 0.
    app.handle(Event::Char(']'))?;
    for event in [
        Event::Char('/'),
        Event::Char('e'),
        Event::Char('s'),
        Event::Char('c'),
    ] {
        app.handle(event)?;
    }
    app.handle(Event::Confirm)?;
    app.handle(Event::Char('['))?;
    assert!(app.screen().text().contains("layer 0/"));
    app.handle(Event::Char(' '))?;
    for ch in "esc l1".chars() {
        app.handle(Event::Char(ch))?;
    }
    app.handle(Event::Confirm)?;
    let text = app.screen().text();
    assert!(text.contains("layer 1/"), "{text}");
    assert!(text.contains("selected Esc"), "{text}");
    // A command runs as if typed after `:`.
    app.handle(Event::Palette)?;
    for ch in "undo".chars() {
        app.handle(Event::Char(ch))?;
    }
    app.handle(Event::Confirm)?;
    let text = app.screen().text();
    assert!(!text.contains("unsaved"), "{text}");
    assert!(!text.contains("find anything"), "{text}");
    Ok(())
}

#[test]
fn catalog_endpoints_with_home_and_end() -> lazykeymap::Result<()> {
    let board = lazykeymap::MemoryBoard::from_definition(
        r#"{"matrix":{"rows":1,"cols":1},"layouts":{"keymap":[["0,0"]]}}"#,
    )?;
    let mut app = lazykeymap::App::new(board.open()?, lazykeymap::TestScreen::new(40, 24));
    app.handle(lazykeymap::Event::Confirm)?;
    app.handle(lazykeymap::Event::End)?;
    assert!(app.screen().text().contains("> ?"));
    app.handle(lazykeymap::Event::Home)?;
    assert!(app.screen().text().contains("> Any"));
    Ok(())
}

#[test]
fn any_stages_a_typed_expression_or_number() -> lazykeymap::Result<()> {
    use lazykeymap::Event;
    let board = lazykeymap::MemoryBoard::from_definition(
        r#"{"matrix":{"rows":1,"cols":1},"layouts":{"keymap":[["0,0"]]}}"#,
    )?;
    let mut app = lazykeymap::App::new(board.open()?, lazykeymap::TestScreen::new(40, 16));
    // As vial-gui's Any button: the expression starts as the key's keycode.
    app.handle(Event::Confirm)?;
    app.handle(Event::Up)?;
    assert!(
        app.screen().text().contains("> Any"),
        "{}",
        app.screen().text()
    );
    app.handle(Event::Confirm)?;
    let text = app.screen().text();
    assert!(text.contains("› KC_NO"), "{text}");
    for _ in 0.."KC_NO".len() {
        app.handle(Event::Backspace)?;
    }
    for ch in "lctl(kc_a)".chars() {
        app.handle(Event::Char(ch))?;
    }
    let text = app.screen().text();
    assert!(text.contains("> LCtl+A  0x0104"), "{text}");
    app.handle(Event::Confirm)?;
    assert!(
        app.screen().text().contains("selected LCtl+A"),
        "{}",
        app.screen().text()
    );
    // A number typed straight into search is listed too.
    app.handle(Event::Confirm)?;
    for ch in "0x5f0d".chars() {
        app.handle(Event::Char(ch))?;
    }
    app.handle(Event::Confirm)?;
    assert!(
        app.screen().text().contains("selected 5F0D"),
        "{}",
        app.screen().text()
    );
    Ok(())
}

#[test]
fn corne_draws_four_rows() -> lazykeymap::Result<()> {
    let board = lazykeymap::MemoryBoard::from_definition(include_str!("fixtures/corne.json"))?;
    let app = lazykeymap::App::new(board.open()?, lazykeymap::TestScreen::new(120, 24));
    let text = app.screen().text();
    assert!(text.contains("selected NO"), "{text}");
    let key_lines: Vec<_> = text
        .lines()
        // Key rows only: not the status bar, and not the key details under the board.
        .filter(|line| line.contains("NO") && !line.contains("selected ") && !line.contains("0x"))
        .collect();
    assert_eq!(key_lines.len(), 4, "{text}");
    let nos: usize = key_lines
        .iter()
        .map(|line| line.matches("NO").count())
        .sum();
    assert_eq!(nos, 46, "{text}");
    assert!(key_lines.iter().any(|line| line.contains("   ")), "{text}");
    Ok(())
}

#[test]
fn multi_line_custom_names_stay_on_one_line() -> lazykeymap::Result<()> {
    let board = lazykeymap::MemoryBoard::from_definition(
        r#"{
          "name": "bt",
          "matrix": { "rows": 1, "cols": 1 },
          "customKeycodes": [{ "name": "BT_NXT", "shortName": "Next\nBT" }],
          "layouts": { "keymap": [["0,0"]] }
        }"#,
    )?;
    let mut app = lazykeymap::App::new(board.open()?, lazykeymap::TestScreen::new(60, 16));
    for ch in "/next bt".chars() {
        app.handle(lazykeymap::Event::Char(ch))?;
    }
    let text = app.screen().text();
    assert!(text.contains("> Next BT"), "{text}");
    assert!(text.lines().count() <= 16, "{text}");
    Ok(())
}

#[test]
fn the_basic_group_is_a_keyboard_and_arrows_move_on_it() -> lazykeymap::Result<()> {
    let board = lazykeymap::MemoryBoard::from_definition(include_str!("fixtures/corne.json"))?;
    let mut app = lazykeymap::App::new(board.open()?, lazykeymap::TestScreen::new(130, 40));
    app.handle(lazykeymap::Event::Confirm)?;
    let text = app.screen().text().to_string();
    assert!(text.contains("Bksp") && text.contains("RShift"), "{text}");
    // From `NO` under the keyboard (after `Any`): up is the bottom-row key above it, up again the left Shift,
    // right along the row to Z, then up the stagger (Z sits under the gap of A and S) and back.
    for (event, landed) in [
        (lazykeymap::Event::Up, "→ LGui"),
        (lazykeymap::Event::Up, "→ LShift"),
        (lazykeymap::Event::Right, "→ Z"),
        (lazykeymap::Event::Up, "→ S"),
        (lazykeymap::Event::Up, "→ W"),
        (lazykeymap::Event::Down, "→ S"),
    ] {
        app.handle(event)?;
        let text = app.screen().text();
        assert!(text.contains(landed), "{landed}: {text}");
    }
    Ok(())
}

#[test]
fn the_key_list_opens_on_the_keys_own_keycode() -> lazykeymap::Result<()> {
    let board = lazykeymap::MemoryBoard::from_definition(include_str!("fixtures/mini.json"))?;
    let mut app = lazykeymap::App::new(board.open()?, lazykeymap::TestScreen::new(130, 40));
    app.handle(lazykeymap::Event::Char('/'))?;
    for ch in "esc".chars() {
        app.handle(lazykeymap::Event::Char(ch))?;
    }
    app.handle(lazykeymap::Event::Confirm)?;
    // Opening the list again highlights Esc, the key's keycode, on the Basic keyboard.
    app.handle(lazykeymap::Event::Confirm)?;
    let text = app.screen().text();
    assert!(text.contains("Esc → Esc"), "{text}");
    Ok(())
}

/// Presses `button` on the first place the screen shows `needle`, as a person aims at it.
fn mouse_at(
    app: &mut lazykeymap::App<lazykeymap::TestScreen>,
    needle: &str,
    button: lazykeymap::Mouse,
) -> lazykeymap::Result<()> {
    mouse_at_nth(app, needle, 0, button)
}

/// Presses `button` on the `nth` place, in reading order, that the screen shows `needle`.
fn mouse_at_nth(
    app: &mut lazykeymap::App<lazykeymap::TestScreen>,
    needle: &str,
    nth: usize,
    button: lazykeymap::Mouse,
) -> lazykeymap::Result<()> {
    let mut plain = String::new();
    let mut chars = app.screen().text().chars();
    while let Some(ch) = chars.next() {
        if ch == '\u{1b}' {
            chars.by_ref().find(|c| *c == 'm');
        } else {
            plain.push(ch);
        }
    }
    let (row, col) = plain
        .lines()
        .enumerate()
        .flat_map(|(row, line)| {
            line.match_indices(needle)
                .map(move |(at, _)| (row, line[..at].chars().count()))
        })
        .nth(nth)
        .unwrap_or_else(|| panic!("no {needle:?} #{nth} in\n{plain}"));
    app.handle(lazykeymap::Event::Mouse {
        button,
        col: col as u16,
        row: row as u16,
    })?;
    Ok(())
}

#[test]
fn hovering_lights_what_a_click_would_act_on() -> lazykeymap::Result<()> {
    use lazykeymap::Mouse::Hover;
    let board = lazykeymap::MemoryBoard::from_definition(include_str!("fixtures/mini.json"))?;
    let mut app = lazykeymap::App::new(board.open()?, lazykeymap::TestScreen::new(100, 30));
    let plain = app.screen().text().to_string();
    mouse_at(&mut app, "/  find", Hover)?;
    let lit = app.screen().text().to_string();
    assert_ne!(lit, plain);
    // Off it, over nothing a click acts on, the screen is as before.
    mouse_at(&mut app, "layer 0/1", Hover)?;
    assert_eq!(app.screen().text(), plain);
    // A key press drops the highlight until the pointer moves again.
    mouse_at(&mut app, "/  find", Hover)?;
    app.handle(lazykeymap::Event::Char('l'))?;
    assert_eq!(app.screen().text(), plain);
    Ok(())
}

#[test]
fn a_board_key_clicked_while_the_list_is_open_becomes_the_target() -> lazykeymap::Result<()> {
    let board = lazykeymap::MemoryBoard::from_definition(include_str!("fixtures/corne.json"))?;
    let mut app = lazykeymap::App::new(board.open()?, lazykeymap::TestScreen::new(130, 40));
    app.handle(lazykeymap::Event::Confirm)?;
    let text = app.screen().text().to_string();
    assert!(
        text.contains("SEARCH") && text.contains("key 0,0"),
        "{text}"
    );
    // The second key on the board, not the one the list was opened on.
    mouse_at_nth(&mut app, "NO", 1, lazykeymap::Mouse::Click)?;
    let text = app.screen().text();
    assert!(
        text.contains("SEARCH") && !text.contains("key 0,0"),
        "{text}"
    );
    Ok(())
}

#[test]
fn a_click_selects_and_a_second_click_opens_or_stages() -> lazykeymap::Result<()> {
    use lazykeymap::Mouse::{Back, Click, WheelUp};
    let board = lazykeymap::MemoryBoard::from_definition(include_str!("fixtures/mini.json"))?;
    let mut app = lazykeymap::App::new(board.open()?, lazykeymap::TestScreen::new(100, 30));
    // The one key is already selected, so a click on it opens the key list.
    mouse_at(&mut app, "▌  NO", Click)?;
    assert!(app.screen().text().contains("SEARCH"));
    // A key on the Basic keyboard previews; the same key again stages it.
    mouse_at(&mut app, "Q    W", Click)?;
    assert!(app.screen().text().contains("NO → Q"));
    mouse_at(&mut app, "Q    W", Click)?;
    let text = app.screen().text();
    assert!(
        text.contains("KEYMAP") && text.contains("1 unsaved"),
        "{text}"
    );
    // A group named in the title switches to it.
    mouse_at(&mut app, "▌  Q", Click)?;
    mouse_at(&mut app, "ISO/JIS", Click)?;
    assert!(app.screen().text().contains("[ISO/JIS]"));
    // The wheel scrolls the list under it, not the board above it.
    let before = app.screen().text().to_string();
    mouse_at(&mut app, "▌", WheelUp)?;
    assert_eq!(app.screen().text(), before);
    // Right-click is Esc.
    mouse_at(&mut app, "ISO/JIS", Back)?;
    assert!(app.screen().text().contains("KEYMAP"));
    // The status bar's help opens help; its esc chip closes it.
    mouse_at(&mut app, "? help", Click)?;
    assert!(app.screen().text().contains("╭─ help"));
    mouse_at(&mut app, "esc  close", Click)?;
    assert!(!app.screen().text().contains("╭─ help"));
    Ok(())
}
