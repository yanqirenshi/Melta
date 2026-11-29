//! 確かめるコマンド（`check`）のテスト。
//!
//! 壊した版は、`melta new` で作った版をテストの中で書き換えて作る。
//! 書き換えた後の JSON の書式は気にしない（check は書式ではなく中身を確かめる）。

mod common;

use common::*;
use serde_json::{json, Value};

fn setup() -> (Book, String) {
    let b = Book::new();
    let e = b.new_edition(ORIGINAL, "fix");
    b.check_ok(&e);
    (b, e)
}

/// 分けたファイルの JSON を、関数で書き換える。
fn edit_part(b: &Book, e: &str, file: &str, f: impl FnOnce(&mut Value)) {
    let mut v = b.part(e, file);
    f(&mut v);
    b.write_part(e, file, &v);
}

fn edit_index(b: &Book, e: &str, f: impl FnOnce(&mut Value)) {
    let mut v = b.index(e);
    f(&mut v);
    b.write_index(e, &v);
}

/// s1 のセクションの children（002_s1.json）。
fn s1_children(v: &mut Value) -> &mut Vec<Value> {
    v["body"][0]["children"].as_array_mut().unwrap()
}

// ------------------------------------------------------------ 通るもの

#[test]
fn original_passes() {
    let b = Book::new();
    b.check_ok(ORIGINAL);
}

#[test]
fn edited_edition_passes() {
    // 約束 6
    let (b, e) = setup();
    b.run("set-text", [e.as_str(), "p2.2", "--text", "二番目の文は日本語です。", "--note", "n"]).ok();
    b.run("set-text", [e.as_str(), "t1", "--cell", "1,0", "--text", "みかん"]).ok();
    b.run("insert", [e.as_str(), "--first-in", "p2", "--text", "先頭。"]).ok();
    b.run("split", [e.as_str(), "l1.1.1", "--text", "a。", "--text", "b。"]).ok();
    b.run("delete", [e.as_str(), "p5.2"]).ok();
    b.check_ok(&e);
}

/// JSON の中で、note か notes を持つのに origin が無いオブジェクトの場所を集める。
fn notes_without_origin(v: &Value, path: &str, out: &mut Vec<String>) {
    match v {
        Value::Object(m) => {
            if (m.contains_key("note") || m.contains_key("notes")) && !m.contains_key("origin") {
                out.push(format!("{path}（id {}）", m.get("id").unwrap_or(&Value::Null)));
            }
            for (k, x) in m {
                notes_without_origin(x, &format!("{path}/{k}"), out);
            }
        }
        Value::Array(a) => {
            for (i, x) in a.iter().enumerate() {
                notes_without_origin(x, &format!("{path}/{i}"), out);
            }
        }
        _ => {}
    }
}

/// 版の中に、note・notes があるのに origin が無い要素が無いことを確かめる（Hefti 2.2.0 の dependentRequired）。
fn assert_notes_have_origin(b: &Book, e: &str) {
    let mut bad = Vec::new();
    for (file, v) in b.parts(e) {
        notes_without_origin(&v, &file, &mut bad);
    }
    assert!(bad.is_empty(), "版 {e} に、note・notes があるのに origin が無い要素がある:\n{}", bad.join("\n"));
}

#[test]
fn every_kind_of_edit_passes_check_with_hefti_2_2_schema() {
    // Melta が書く版が、Hefti 2.2.0 のスキーマ（edition・origin・note・notes）を通ることを、
    // 直す・足す・分ける・消す（理由あり・なし）、表のセル、図、キャプション、版から次の版、を一通り行って確かめる。
    // 1 つずつ check して、どの編集で通らなくなったかが分かるようにする。
    let (b, e) = setup();
    let steps: Vec<Vec<&str>> = vec![
        vec!["set-text", "p2.2", "--text", "二番目の文は日本語です。", "--note", "「曰」を「日」に修正"],
        vec!["set-text", "p2.1", "--text", "最初の文。"],
        vec!["insert", "--after", "p2.1", "--text", "足した文。", "--note", "脱落"],
        vec!["insert", "--first-in", "p4", "--text", "先頭に足した文。"],
        vec!["split", "l1.1.1", "--text", "一つ目の", "--text", "項目です。", "--note", "区切りの誤り"],
        vec!["split", "p6.2", "--text", "行は", "--text", "二十五あります。"],
        vec!["delete", "p2.3", "--note", "重複"],
        vec!["delete", "p5.2"],
        vec!["set-text", "t1", "--cell", "1,0", "--text", "みかん", "--note", "誤認識"],
        vec!["set-text", "t2", "--cell", "10,1", "--text", "100"],
        vec!["set-text", "f1", "--index", "0", "--text", "図の中の文字", "--note", "「宇」を「字」に修正"],
        vec!["set-text", "f2", "--index", "3", "--text", "出力"],
        vec!["set-text", "c1", "--text", "図1 テストの図（改）", "--note", "用語"],
        vec!["set-text", "c2", "--text", "表1 直した説明"],
        vec!["set-text", "p7.1", "--text", "引用符 \" と \\ を含む文。", "--note", "記号"],
    ];
    for step in &steps {
        let mut args = vec![step[0], e.as_str()];
        args.extend(&step[1..]);
        b.run(step[0], &args[1..]).ok();
        let r = b.run("check", [e.as_str()]);
        assert!(r.success(), "{step:?} の後の版 {e} を、check が拒否した\n{}{}", r.stdout, r.stderr);
    }
    assert_notes_have_origin(&b, &e);
    assert!(!b.index(&e)["edition"]["retired_notes"].is_null(), "理由を付けて消したのに retired_notes が無い");

    // 版から次の版。前の版で直した・足した要素を、さらに直す
    let e2 = b.new_edition(&e, "next");
    b.check_ok(&e2);
    let steps2: Vec<Vec<&str>> = vec![
        vec!["set-text", "p2.2", "--text", "二番目の文は、日本語です。", "--note", "読点"],
        vec!["set-text", "p2.4", "--text", "足した文を直した。"],
        vec!["delete", "p2.1", "--note", "不要"],
        vec!["set-text", "t1", "--cell", "1,0", "--text", "蜜柑", "--note", "表記"],
        vec!["set-text", "f1", "--index", "1", "--text", "矢印（右）", "--note", "補った"],
        vec!["set-text", "c1", "--text", "図1 テストの図（再）"],
        vec!["insert", "--after", "p2.2", "--text", "次の版で足した文。", "--note", "補足"],
    ];
    for step in &steps2 {
        let mut args = vec![step[0], e2.as_str()];
        args.extend(&step[1..]);
        b.run(step[0], &args[1..]).ok();
        let r = b.run("check", [e2.as_str()]);
        assert!(r.success(), "{step:?} の後の版 {e2} を、check が拒否した\n{}{}", r.stdout, r.stderr);
    }
    assert_notes_have_origin(&b, &e2);
    assert_eq!(b.get(&e2, "p2.2")["origin"]["edition"], e.as_str(), "次の版の origin は、元にした版を指す");
    // 前の版も original も、変わらず通る
    b.check_ok(&e);
    b.check_ok(ORIGINAL);
}

#[test]
fn unknown_properties_are_allowed() {
    // スキーマは知らないプロパティを許す
    let (b, e) = setup();
    edit_part(&b, &e, "002_s1.json", |v| {
        s1_children(v)[0]["sentences"][0]["comment"] = json!("後工程が足した情報");
    });
    b.check_ok(&e);
}

#[test]
fn check_rejects_unknown_edition() {
    let b = Book::new();
    b.run("check", ["99_nothing"]).fails("無い版");
    b.run("check", ["../structure/original"]).fails("不正な版の名前");
}

// ------------------------------------------------------------ 1. スキーマ

#[test]
fn detects_schema_violation_in_part() {
    let (b, e) = setup();
    edit_part(&b, &e, "002_s1.json", |v| {
        s1_children(v)[0]["sentences"][0].as_object_mut().unwrap().remove("text");
    });
    b.check_fails_because(&e, "センテンスに text が無い", "[スキーマ] 002_s1.json");
}

#[test]
fn detects_bad_sentence_id_pattern() {
    let (b, e) = setup();
    edit_part(&b, &e, "002_s1.json", |v| {
        s1_children(v)[0]["sentences"][0]["id"] = json!("x2.1");
    });
    b.check_fails_because(&e, "センテンスの ID の形が違う", "[スキーマ] 002_s1.json");
}

#[test]
fn detects_schema_violation_in_index() {
    let (b, e) = setup();
    edit_index(&b, &e, |v| v["version"] = json!(3));
    b.check_fails_because(&e, "index.json の version が 2 でない", "[スキーマ] index.json");
}

#[test]
fn detects_broken_json() {
    let (b, e) = setup();
    let p = b.edition(&e).join("003_s1.1.json");
    std::fs::write(&p, "{ \"version\": 2, ").unwrap();
    b.check_fails_because(&e, "JSON として読めない", "[JSON]");
}

#[test]
fn detects_odd_shapes_without_panic() {
    // 形のおかしい JSON でも、パニックせずに問題として出す
    let cases: Vec<(&str, &str, Breaker)> = vec![
        ("002_s1.json", "body が文字列", |v| v["body"] = json!("x")),
        ("002_s1.json", "body が空", |v| v["body"] = json!([])),
        ("002_s1.json", "children が数", |v| v["body"][0]["children"] = json!(1)),
        ("002_s1.json", "sentences が null", |v| v["body"][0]["children"][0]["sentences"] = Value::Null),
        ("002_s1.json", "センテンスが文字列", |v| v["body"][0]["children"][0]["sentences"][0] = json!("文")),
        ("002_s1.json", "id が数", |v| v["body"][0]["children"][0]["id"] = json!(2)),
        ("002_s1.json", "type が無い", |v| {
            v["body"][0]["children"][0].as_object_mut().unwrap().remove("type");
        }),
        ("002_s1.json", "section_ref に file が無い", |v| {
            v["body"][0]["children"][4].as_object_mut().unwrap().remove("file");
        }),
        ("004_s1.2.json", "セルが配列でない", |v| v["body"][0]["children"][2]["cells"] = json!({})),
        ("002_s1.json", "ファイル全体が配列", |v| *v = json!([1, 2])),
    ];
    for (file, why, f) in cases {
        let (b, e) = setup();
        edit_part(&b, &e, file, f);
        b.check_fails(&e, why);
    }
}

#[test]
fn detects_odd_index_without_panic() {
    let cases: Vec<(&str, Breaker)> = vec![
        ("files が null", |v| v["files"] = Value::Null),
        ("toc がオブジェクト", |v| v["toc"] = json!({})),
        ("edition が文字列", |v| v["edition"] = json!("01_fix")),
        ("index.json 全体が数", |v| *v = json!(1)),
    ];
    for (why, f) in cases {
        let (b, e) = setup();
        edit_index(&b, &e, f);
        b.check_fails(&e, why);
    }
    // index.json が空のファイル
    let (b, e) = setup();
    std::fs::write(b.edition(&e).join("index.json"), "").unwrap();
    b.check_fails(&e, "index.json が空");
}

#[test]
fn other_commands_do_not_panic_on_broken_edition() {
    // 壊れた版に対しても、ほかのコマンドはパニックしない（成功するか、エラーで終わる）
    let (b, e) = setup();
    std::fs::write(b.edition(&e).join("003_s1.1.json"), "{ \"version\": 2, ").unwrap();
    let runs = [
        b.run("toc", [e.as_str()]),
        b.run("show", [e.as_str(), "p3.1"]),
        b.run("show", [e.as_str(), "--file", "003_s1.1.json"]),
        b.run("set-text", [e.as_str(), "p2.2", "--text", "x"]),
        b.run("diff", [ORIGINAL, e.as_str()]),
        b.run("new", ["--from", e.as_str(), "--editor", "next"]),
        b.run("list", Vec::<&str>::new()),
    ];
    for (i, r) in runs.iter().enumerate() {
        r.not_panicked(&format!("壊れた版に対するコマンド {i}"));
    }
}

// ------------------------------------------------------------ 2. ID の重複

#[test]
fn detects_duplicate_sentence_id_across_files() {
    // 約束 7
    let (b, e) = setup();
    edit_part(&b, &e, "005_s2.json", |v| {
        s1_children(v)[0]["sentences"][0]["id"] = json!("p2.1");
    });
    b.check_fails_because(&e, "別のファイルのセンテンスと ID が重複", "[ID] p2.1");
}

#[test]
fn detects_duplicate_id_in_same_paragraph() {
    let (b, e) = setup();
    edit_part(&b, &e, "002_s1.json", |v| {
        s1_children(v)[0]["sentences"][1]["id"] = json!("p2.1");
    });
    b.check_fails_because(&e, "同じパラグラフでセンテンスの ID が重複", "[ID] p2.1");
}

#[test]
fn detects_duplicate_element_id() {
    let (b, e) = setup();
    edit_part(&b, &e, "004_s1.2.json", |v| {
        s1_children(v)[1]["id"] = json!("c1"); // c2 → c1（002_s1.json にある）
    });
    b.check_fails_because(&e, "キャプションの ID が重複", "[ID] c1");
}

// ------------------------------------------------------------ 3. section_ref の先

#[test]
fn detects_section_ref_to_missing_file() {
    // 約束 7
    let (b, e) = setup();
    edit_part(&b, &e, "002_s1.json", |v| {
        let r = s1_children(v).iter_mut().find(|c| c["id"] == "s1.1").unwrap();
        r["file"] = json!("099_s1.1.json");
    });
    b.check_fails_because(&e, "section_ref の先のファイルが無い", "[section_ref]");
}

#[test]
fn detects_missing_referenced_file() {
    let (b, e) = setup();
    std::fs::remove_file(b.edition(&e).join("003_s1.1.json")).unwrap();
    b.check_fails_because(&e, "section_ref の先のファイルを消した", "[section_ref]");
}

// ------------------------------------------------------------ 4. files・toc と実際のファイル

#[test]
fn detects_file_missing_from_index_files() {
    // 約束 7: files と実際のファイルの不一致（実際にあるファイルが files に無い）
    let (b, e) = setup();
    edit_index(&b, &e, |v| {
        let files = v["files"].as_array_mut().unwrap();
        files.retain(|f| f["file"] != "005_s2.json");
    });
    b.check_fails_because(&e, "005_s2.json が files に無い", "[files] 005_s2.json");
}

#[test]
fn detects_index_files_entry_without_file() {
    // files にあるのに、実際のファイルが無い
    let (b, e) = setup();
    edit_index(&b, &e, |v| {
        v["files"].as_array_mut().unwrap().push(json!({"file": "006_s3.json", "id": "s3", "chars": 1, "json_chars": 1}));
    });
    b.check_fails_because(&e, "files にある 006_s3.json が無い", "[files]");
}

#[test]
fn detects_stray_part_file() {
    // files に無い分けたファイルが、版のフォルダにある
    let (b, e) = setup();
    let mut v = b.part(&e, "005_s2.json");
    v["file"] = json!("006_s2.json");
    b.write_part(&e, "006_s2.json", &v);
    b.check_fails_because(&e, "files に無い 006_s2.json がある", "[files] 006_s2.json");
}

#[test]
fn detects_toc_mismatch() {
    let (b, e) = setup();
    edit_index(&b, &e, |v| {
        // s1.2 の子の s1.2.1 を目次から消す
        v["toc"][0]["children"][1]["children"] = json!([]);
    });
    b.check_fails_because(&e, "toc に s1.2.1 が無い", "[toc]");
}

#[test]
fn detects_toc_file_mismatch() {
    let (b, e) = setup();
    edit_index(&b, &e, |v| {
        v["toc"][0]["children"][0]["file"] = json!("004_s1.2.json"); // s1.1 は 003_s1.1.json
    });
    b.check_fails_because(&e, "toc の file が実際と違う", "[toc]");
}

#[test]
fn detects_part_file_name_mismatch() {
    let (b, e) = setup();
    edit_part(&b, &e, "003_s1.1.json", |v| v["file"] = json!("009_s1.1.json"));
    b.check_fails_because(&e, "ファイルの中の file がファイル名と違う", "[files] 003_s1.1.json");
}

// ------------------------------------------------------------ 5. retired_ids

#[test]
fn detects_retired_id_still_present() {
    // 約束 7
    let (b, e) = setup();
    edit_index(&b, &e, |v| v["edition"]["retired_ids"] = json!(["p2.1"]));
    b.check_fails_because(&e, "retired_ids の p2.1 が版に残っている", "[retired_ids]");
}

#[test]
fn detects_malformed_retired_ids() {
    // retired_ids は「消した ID の一覧」（配列）。配列でなければ、問題として出す。
    // 文字列 "p2.1" の p2.1 は版に残っているので、見逃すと約束 5（retired_ids の ID が残っていない）も確かめられない。
    // check は edition の形も確かめる（決まったこと）。スキーマ（2.2.0）でも拒否されるが、ここでは check 自身の [edition] を見る。
    let (b, e) = setup();
    edit_index(&b, &e, |v| v["edition"]["retired_ids"] = json!("p2.1"));
    b.check_fails_because(&e, "retired_ids が配列でなく文字列", "[edition]");
}

/// edition を壊す方法の一覧（理由, 壊し方）。
type Breaker = fn(&mut Value);

fn edition_breakers() -> Vec<(&'static str, Breaker)> {
    fn ed(v: &mut Value) -> &mut serde_json::Map<String, Value> {
        v["edition"].as_object_mut().unwrap()
    }
    vec![
        // 1. edition があり、オブジェクトである
        ("edition が無い", |v| {
            v.as_object_mut().unwrap().remove("edition");
        }),
        ("edition が文字列", |v| v["edition"] = json!("01_fix")),
        ("edition が配列", |v| v["edition"] = json!([])),
        ("edition が null", |v| v["edition"] = Value::Null),
        // 2. name、base、editor、created_at が文字列である
        ("name が数", |v| v["edition"]["name"] = json!(1)),
        ("name が無い", |v| {
            ed(v).remove("name");
        }),
        ("base が null", |v| v["edition"]["base"] = Value::Null),
        ("base が無い", |v| {
            ed(v).remove("base");
        }),
        ("editor が配列", |v| v["edition"]["editor"] = json!(["fix"])),
        ("editor が無い", |v| {
            ed(v).remove("editor");
        }),
        ("created_at が数", |v| v["edition"]["created_at"] = json!(20261124)),
        ("created_at が無い", |v| {
            ed(v).remove("created_at");
        }),
        // 3. retired_ids が文字列の配列である（無いのも不可）
        ("retired_ids が無い", |v| {
            ed(v).remove("retired_ids");
        }),
        ("retired_ids が文字列", |v| v["edition"]["retired_ids"] = json!("p2.9")),
        ("retired_ids に数が入っている", |v| v["edition"]["retired_ids"] = json!(["p2.9", 3])),
        ("retired_ids が null", |v| v["edition"]["retired_ids"] = Value::Null),
        // 4. retired_notes は、あればオブジェクトで、値が文字列である
        ("retired_notes が配列", |v| v["edition"]["retired_notes"] = json!(["重複"])),
        ("retired_notes が文字列", |v| v["edition"]["retired_notes"] = json!("重複")),
        ("retired_notes の値が数", |v| v["edition"]["retired_notes"] = json!({"p2.9": 1})),
        ("retired_notes の値が null", |v| v["edition"]["retired_notes"] = json!({"p2.9": null})),
    ]
}

#[test]
fn detects_malformed_edition() {
    for (why, f) in edition_breakers() {
        let (b, e) = setup();
        edit_index(&b, &e, f);
        b.check_fails_because(&e, why, "[edition]");
    }
}

#[test]
fn well_formed_retired_notes_is_fine() {
    let (b, e) = setup();
    edit_index(&b, &e, |v| {
        v["edition"]["retired_ids"] = json!(["p2.9"]);
        v["edition"]["retired_notes"] = json!({"p2.9": "重複"});
    });
    b.check_ok(&e);
    // retired_notes は無くてもよい
    edit_index(&b, &e, |v| {
        v["edition"].as_object_mut().unwrap().remove("retired_notes");
    });
    b.check_ok(&e);
}

#[test]
fn edits_stop_on_malformed_edition() {
    // 形が壊れた版に対して、編集のコマンドはエラーで止まり、版のファイルを変えない
    for (why, f) in edition_breakers() {
        let (b, e) = setup();
        edit_index(&b, &e, f);
        let before = b.snapshot(&e);
        let runs = [
            ("set-text", b.run("set-text", [e.as_str(), "p2.2", "--text", "x。"])),
            ("set-text --cell", b.run("set-text", [e.as_str(), "t1", "--cell", "1,0", "--text", "x"])),
            ("set-text --index", b.run("set-text", [e.as_str(), "f1", "--index", "0", "--text", "x"])),
            ("insert", b.run("insert", [e.as_str(), "--after", "p2.1", "--text", "x。"])),
            ("split", b.run("split", [e.as_str(), "p2.2", "--text", "a。", "--text", "b。"])),
            ("delete", b.run("delete", [e.as_str(), "p2.3", "--note", "n"])),
        ];
        for (cmd, r) in &runs {
            r.fails(&format!("{why} の版に {cmd}"));
        }
        assert!(b.snapshot(&e) == before, "{why} の版に編集のコマンドを実行したら、版が変わった");
    }
}

#[test]
fn new_stops_on_malformed_base_edition() {
    // 壊し方ごとに確かめ、見逃したものをまとめて報告する
    let mut missed = Vec::new();
    for (why, f) in edition_breakers() {
        let (b, e) = setup();
        edit_index(&b, &e, f);
        let before = b.snapshot(&e);
        let dirs = b.edition_dirs();
        let r = b.run("new", ["--from", e.as_str(), "--editor", "next"]);
        r.not_panicked(why);
        if r.success() || r.stderr.trim().is_empty() {
            missed.push(format!("{why}（stdout: {}）", r.stdout.trim()));
        } else {
            assert_eq!(b.edition_dirs(), dirs, "元の版の {why} なのに、新しい版のフォルダができた");
        }
        assert!(b.snapshot(&e) == before, "new で元の版が変わった（{why}）");
    }
    assert!(missed.is_empty(), "new が、edition の壊れた元の版から版を作った:\n{}", missed.join("\n"));
}

// ------------------------------------------------------------ 図の notes

/// 005_s2.json の f2（s2 の children の 4 つ目。text は 6 要素）。
fn f2(v: &mut Value) -> &mut Value {
    let f = &mut v["body"][0]["children"][3];
    assert_eq!(f["id"], "f2", "テスト用の原本の f2 の位置が変わった");
    f
}

#[test]
fn figure_notes_well_formed_passes() {
    let (b, e) = setup();
    b.run("set-text", [e.as_str(), "f2", "--index", "0", "--text", "1.", "--note", "n0"]).ok();
    b.run("set-text", [e.as_str(), "f2", "--index", "5", "--text", "保存。", "--note", "n5"]).ok();
    b.check_ok(&e);
    // 手で書いた正しい notes も通る（配列の最後の index まで）
    edit_part(&b, &e, "005_s2.json", |v| f2(v)["notes"] = json!({"0": "a", "5": "b"}));
    b.check_ok(&e);
}

/// 図に、正しい形の origin（Melta が書くのと同じ形）を付ける。
/// Hefti 2.2.0 のスキーマは「notes があれば origin が必須」（dependentRequired）なので、
/// notes を手で書くテストは、先に origin を付けておく。付けないと、スキーマで先に落ちて、
/// notes そのものの問題を check が見つけたかどうかを確かめられない。
fn with_figure_origin(f: &mut Value) {
    let id = f["id"].as_str().unwrap().to_string();
    f["origin"] = json!({"edition": ORIGINAL, "ids": [id], "text": f["text"].clone()});
}

/// 図の notes のテストで、check 自身の notes の確かめ（[notes]）で落ちたことを確かめる。
/// スキーマの問題は、図の要素の oneOf に合わないとしか出ず、理由（notes の形か、origin の不足か）を区別できない。
/// origin の不足で落ちていないことは、figure_with_origin_and_no_notes_passes（origin だけなら通る）で確かめる。
fn check_fails_for_notes(b: &Book, e: &str, why: &str) {
    b.check_fails_because(e, why, "[notes]");
}

#[test]
fn figure_with_origin_and_no_notes_passes() {
    // notes のテストの前提: 手で付けた origin だけなら通る
    let (b, e) = setup();
    edit_part(&b, &e, "005_s2.json", |v| with_figure_origin(f2(v)));
    edit_part(&b, &e, "002_s1.json", |v| {
        with_figure_origin(s1_children(v).iter_mut().find(|c| c["id"] == "f1").unwrap())
    });
    b.check_ok(&e);
}

#[test]
fn detects_figure_notes_without_origin() {
    // notes があるのに origin が無い図は、スキーマ（dependentRequired）で拒否される
    let (b, e) = setup();
    edit_part(&b, &e, "005_s2.json", |v| f2(v)["notes"] = json!({"0": "a"}));
    b.check_fails_because(&e, "origin の無い図に notes", "[スキーマ] 005_s2.json");
}

#[test]
fn detects_malformed_figure_notes() {
    let cases: Vec<(&str, Breaker)> = vec![
        ("notes が配列", |v| f2(v)["notes"] = json!(["a"])),
        ("notes が文字列", |v| f2(v)["notes"] = json!("a")),
        ("notes が null", |v| f2(v)["notes"] = Value::Null),
        ("notes のキーが配列の範囲外（6）", |v| f2(v)["notes"] = json!({"6": "a"})),
        ("notes のキーが大きな数", |v| f2(v)["notes"] = json!({"99": "a"})),
        ("notes のキーが負の数", |v| f2(v)["notes"] = json!({"-1": "a"})),
        ("notes のキーが数でない", |v| f2(v)["notes"] = json!({"a": "a"})),
        ("notes のキーが空", |v| f2(v)["notes"] = json!({"": "a"})),
        ("notes の値が数", |v| f2(v)["notes"] = json!({"0": 1})),
        ("notes の値が null", |v| f2(v)["notes"] = json!({"0": null})),
        ("notes の値がオブジェクト", |v| f2(v)["notes"] = json!({"0": {"text": "a"}})),
    ];
    for (why, f) in cases {
        let (b, e) = setup();
        edit_part(&b, &e, "005_s2.json", |v| with_figure_origin(f2(v)));
        edit_part(&b, &e, "005_s2.json", f);
        check_fails_for_notes(&b, &e, why);
    }
}

#[test]
fn figure_notes_key_range_follows_text_length() {
    // f1 の text は 2 要素なので、キー "2" は範囲外
    let (b, e) = setup();
    edit_part(&b, &e, "002_s1.json", |v| {
        let f = s1_children(v).iter_mut().find(|c| c["id"] == "f1").unwrap();
        with_figure_origin(f);
        f["notes"] = json!({"1": "a"});
    });
    b.check_ok(&e);
    edit_part(&b, &e, "002_s1.json", |v| {
        let f = s1_children(v).iter_mut().find(|c| c["id"] == "f1").unwrap();
        f["notes"] = json!({"1": "a", "2": "b"});
    });
    check_fails_for_notes(&b, &e, "f1 の notes のキー 2 が配列の範囲外");
}

#[test]
fn retired_id_not_present_is_fine() {
    let (b, e) = setup();
    edit_index(&b, &e, |v| v["edition"]["retired_ids"] = json!(["p2.9"]));
    b.check_ok(&e);
}

// ------------------------------------------------------------ 6. edition.name

#[test]
fn detects_edition_name_mismatch() {
    let (b, e) = setup();
    edit_index(&b, &e, |v| v["edition"]["name"] = json!("99_other"));
    b.check_fails_because(&e, "edition.name がフォルダ名と違う", "[edition]");
}

#[test]
fn detects_copied_edition_folder() {
    // フォルダをコピーして名前を変えただけの版は、edition.name が合わない
    let (b, e) = setup();
    copy_dir(&b.edition(&e), &b.edition("02_copy"));
    b.check_fails_because("02_copy", "edition.name がフォルダ名と違う（コピーした版）", "[edition]");
}

#[test]
fn check_does_not_modify_edition() {
    let (b, e) = setup();
    b.run("set-text", [e.as_str(), "p2.2", "--text", "x。"]).ok();
    let before = b.snapshot(&e);
    let before_original = b.snapshot(ORIGINAL);
    b.check_ok(&e);
    b.check_ok(ORIGINAL);
    assert!(b.snapshot(&e) == before, "check が版を書き換えた");
    edit_index(&b, &e, |v| v["edition"]["retired_ids"] = json!(["p2.1"]));
    let broken = b.snapshot(&e);
    b.check_fails_because(&e, "retired_ids", "[retired_ids]");
    assert!(b.snapshot(&e) == broken, "check が壊れた版を書き換えた");
    assert!(b.snapshot(ORIGINAL) == before_original, "check が original を書き換えた");
}
