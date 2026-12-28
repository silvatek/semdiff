//! Tests of the HTML view of a semdif file.

use crate::main::run;
use std::collections::BTreeMap;
use std::fs;

fn semdif_with_summary() -> &'static str {
    "\
header:
  semdiff: \"0.1.0\"
  timestamp: \"2020-01-01T00:00:00Z\"
  hash: \"sha256\"
  text-encoding: \"utf-8\"
  binary-encoding: \"base64\"
summary:
  changes: 2
  files: 1
  lines-added: 3
  lines-removed: 1
changes:
  - type: file-added
    scope: \".\"
    details:
      path: \"secret-note.txt\"
      hash: \"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\"
      contents: \"not shown yet\"
"
}

const PAGE_WITH_SUMMARY: &str = "\
<!DOCTYPE html>
<html lang=\"en\">
<head>
  <meta charset=\"utf-8\">
  <title>semdif</title>
  <style>
    body {
      font-family: sans-serif;
      line-height: 1.4;
      margin: 2rem;
    }
    .overview {
      display: grid;
      grid-template-columns: repeat(3, minmax(0, 1fr));
      column-gap: 2rem;
      align-items: start;
    }
    dl {
      display: grid;
      grid-template-columns: max-content auto;
      gap: 0.25rem 1rem;
    }
    dt {
      font-weight: bold;
    }
    dd {
      margin: 0;
    }
    dl.summary dd {
      text-align: right;
    }
    dl.summary .total {
      border-top: 1px solid #ccc;
      padding-top: 0.25rem;
    }
    dl.legend {
      grid-template-columns: max-content;
      width: max-content;
      gap: 0;
    }
    dl.legend dd {
      padding: 0.25rem 0.5rem;
      border: 1px solid #ccc;
    }
    dl.legend dd + dd {
      margin-top: -1px;
    }
    table {
      border-collapse: collapse;
      width: 100%;
    }
    th, td {
      vertical-align: top;
      width: 50%;
      padding: 0.25rem 0.5rem;
      border: 1px solid #ccc;
    }
    .line-number {
      width: 1%;
      color: #666;
      white-space: nowrap;
    }
    .line-number pre {
      text-align: right;
    }
    pre {
      margin: 0;
      white-space: pre-wrap;
    }
    .line-added,
    .line-removed,
    .line-modified {
      background: #e4d0f8;
    }
    .line-added.comment,
    .line-added.whitespace {
      background: #d8f5d0;
    }
    .line-removed.comment,
    .line-removed.whitespace {
      background: #f8d0d0;
    }
    .line-modified.comment,
    .line-modified.whitespace {
      background: #d0e4f8;
    }
    .named-block-added,
    .whitespace-added {
      background: #d8f5d0;
    }
    .named-block-removed,
    .whitespace-removed {
      background: #f8d0d0;
    }
    .span-changed {
      background: #d0e4f8;
    }
    .line-skipped {
      color: #666;
      background: #f3f3f3;
      text-align: center;
    }
    .line-skipped pre {
      text-align: center;
    }
  </style>
</head>
<body>
  <h1>semdif</h1>
  <div class=\"overview\">
  <section>
    <h2>Header</h2>
    <dl>
      <dt>semdiff</dt>
      <dd>0.1.0</dd>
      <dt>timestamp</dt>
      <dd>2020-01-01, 00:00:00 UTC</dd>
      <dt>hash</dt>
      <dd>sha256</dd>
      <dt>text-encoding</dt>
      <dd>utf-8</dd>
      <dt>binary-encoding</dt>
      <dd>base64</dd>
    </dl>
  </section>
  <section>
    <h2>Summary</h2>
    <dl class=\"summary\">
      <dt>file-added</dt>
      <dd>1</dd>
      <dt class=\"total\">Total changes</dt>
      <dd class=\"total\">2</dd>
    </dl>
  </section>
  <section>
    <h2>Legend</h2>
    <dl class=\"legend\">
      <dd class=\"line-added\">line added, removed or modified</dd>
      <dd class=\"line-added comment\">comment or whitespace line added</dd>
      <dd class=\"line-removed comment\">comment or whitespace line removed</dd>
      <dd class=\"line-modified comment\">comment or whitespace line modified</dd>
      <dd class=\"named-block-added\">named block added</dd>
      <dd class=\"named-block-removed\">named block removed</dd>
      <dd><span class=\"span-changed\">identifier, import, constant, or expression changed</span></dd>
      <dd><span class=\"whitespace-added\">whitespace added</span></dd>
      <dd><span class=\"whitespace-removed\">whitespace removed</span></dd>
      <dd class=\"line-skipped\">skipped lines</dd>
    </dl>
  </section>
  </div>
</body>
</html>
";

const PAGE_HEADER_ONLY: &str = "\
<!DOCTYPE html>
<html lang=\"en\">
<head>
  <meta charset=\"utf-8\">
  <title>semdif</title>
  <style>
    body {
      font-family: sans-serif;
      line-height: 1.4;
      margin: 2rem;
    }
    .overview {
      display: grid;
      grid-template-columns: repeat(3, minmax(0, 1fr));
      column-gap: 2rem;
      align-items: start;
    }
    dl {
      display: grid;
      grid-template-columns: max-content auto;
      gap: 0.25rem 1rem;
    }
    dt {
      font-weight: bold;
    }
    dd {
      margin: 0;
    }
    dl.summary dd {
      text-align: right;
    }
    dl.summary .total {
      border-top: 1px solid #ccc;
      padding-top: 0.25rem;
    }
    dl.legend {
      grid-template-columns: max-content;
      width: max-content;
      gap: 0;
    }
    dl.legend dd {
      padding: 0.25rem 0.5rem;
      border: 1px solid #ccc;
    }
    dl.legend dd + dd {
      margin-top: -1px;
    }
    table {
      border-collapse: collapse;
      width: 100%;
    }
    th, td {
      vertical-align: top;
      width: 50%;
      padding: 0.25rem 0.5rem;
      border: 1px solid #ccc;
    }
    .line-number {
      width: 1%;
      color: #666;
      white-space: nowrap;
    }
    .line-number pre {
      text-align: right;
    }
    pre {
      margin: 0;
      white-space: pre-wrap;
    }
    .line-added,
    .line-removed,
    .line-modified {
      background: #e4d0f8;
    }
    .line-added.comment,
    .line-added.whitespace {
      background: #d8f5d0;
    }
    .line-removed.comment,
    .line-removed.whitespace {
      background: #f8d0d0;
    }
    .line-modified.comment,
    .line-modified.whitespace {
      background: #d0e4f8;
    }
    .named-block-added,
    .whitespace-added {
      background: #d8f5d0;
    }
    .named-block-removed,
    .whitespace-removed {
      background: #f8d0d0;
    }
    .span-changed {
      background: #d0e4f8;
    }
    .line-skipped {
      color: #666;
      background: #f3f3f3;
      text-align: center;
    }
    .line-skipped pre {
      text-align: center;
    }
  </style>
</head>
<body>
  <h1>semdif</h1>
  <div class=\"overview\">
  <section>
    <h2>Header</h2>
    <dl>
      <dt>semdiff</dt>
      <dd>0.1.0</dd>
      <dt>timestamp</dt>
      <dd>2020-01-01, 00:00:00 UTC</dd>
      <dt>hash</dt>
      <dd>sha256</dd>
      <dt>text-encoding</dt>
      <dd>utf-8</dd>
      <dt>binary-encoding</dt>
      <dd>base64</dd>
    </dl>
  </section>
  <section>
    <h2>Legend</h2>
    <dl class=\"legend\">
      <dd class=\"line-added\">line added, removed or modified</dd>
      <dd class=\"line-added comment\">comment or whitespace line added</dd>
      <dd class=\"line-removed comment\">comment or whitespace line removed</dd>
      <dd class=\"line-modified comment\">comment or whitespace line modified</dd>
      <dd class=\"named-block-added\">named block added</dd>
      <dd class=\"named-block-removed\">named block removed</dd>
      <dd><span class=\"span-changed\">identifier, import, constant, or expression changed</span></dd>
      <dd><span class=\"whitespace-added\">whitespace added</span></dd>
      <dd><span class=\"whitespace-removed\">whitespace removed</span></dd>
      <dd class=\"line-skipped\">skipped lines</dd>
    </dl>
  </section>
  </div>
</body>
</html>
";

#[test]
fn writes_the_header_and_summary_to_an_html_file() {
    let root = std::env::temp_dir().join(format!("semdiff-html-file-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let semdif = root.join("out.yml");
    let html = root.join("out.html");
    fs::write(&semdif, semdif_with_summary()).unwrap();

    let semdif_arg = semdif.to_str().unwrap();
    let html_arg = html.to_str().unwrap();
    let output = run(&["html", semdif_arg, html_arg]);
    let stderr = String::from_utf8(output.stderr).expect("stderr was not utf-8");
    let stdout = String::from_utf8(output.stdout).expect("stdout was not utf-8");

    assert!(output.status.success(), "{stderr}");
    assert!(stdout.is_empty(), "{stdout}");
    assert!(stderr.is_empty(), "{stderr}");
    let page = fs::read_to_string(&html).expect("html file");
    assert_eq!(page, PAGE_WITH_SUMMARY);
    assert!(!page.contains("secret-note"));
    assert!(!page.contains("not shown yet"));

    let _ = fs::remove_dir_all(root);
}

#[test]
fn a_semdif_without_a_summary_shows_the_header_only() {
    let root = std::env::temp_dir().join(format!("semdiff-html-header-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let semdif = root.join("out.yml");
    let html = root.join("out.html");
    fs::write(
        &semdif,
        "\
header:
  semdiff: \"0.1.0\"
  timestamp: \"2020-01-01T00:00:00Z\"
  hash: \"sha256\"
  text-encoding: \"utf-8\"
  binary-encoding: \"base64\"
",
    )
    .unwrap();

    let output = run(&["html", semdif.to_str().unwrap(), html.to_str().unwrap()]);
    let stderr = String::from_utf8(output.stderr).expect("stderr was not utf-8");
    assert!(output.status.success(), "{stderr}");
    assert_eq!(fs::read_to_string(&html).unwrap(), PAGE_HEADER_ONLY);

    let _ = fs::remove_dir_all(root);
}

#[test]
fn shows_added_and_removed_lines_in_two_columns() {
    let root = std::env::temp_dir().join(format!("semdiff-html-lines-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let semdif = root.join("out.yml");
    let html = root.join("out.html");
    fs::write(
        &semdif,
        "\
header:
  semdiff: \"0.1.0\"
  timestamp: \"2020-01-01T00:00:00Z\"
  hash: \"sha256\"
  text-encoding: \"utf-8\"
  binary-encoding: \"base64\"
summary:
  changes: 9
  files: 2
  lines-added: 3
  lines-removed: 3
changes:
  - type: identifier-renamed
    scope: \"src/main.rs:1\"
    details:
      new: 1
      oldname: \"alpha\"
      newname: \"beta\"
  - type: line-removed
    scope: \"note.txt\"
    details:
      old: 2
      lines: -1
      new: 2
      text: \"gone\"
  - type: line-modified
    scope: \"note.txt\"
    details:
      old: 1
      lines: +0
      new: 1
      text: \"kept secret\"
  - type: line-added
    scope: \"note.txt\"
    details:
      old: 3
      lines: +1
      new: 2
      text: \"a < b\"
  - type: named-block-removed
    scope: \"src/main.rs\"
    details:
      old: 4
      lines: -2
      new: 4
      text: \"fn old() {\\n}\"
      category: \"function\"
      name: \"old\"
  - type: named-block-added
    scope: \"src/main.rs[Count]\"
    details:
      old: 8
      lines: +2
      new: 6
      text: \"fn step(&self) {\\n}\"
      category: \"method\"
      name: \"step\"
  - type: constant-changed
    scope: \"src/main.rs:2\"
    details:
      new: 2
      oldvalue: \"1\"
      newvalue: \"42\"
  - type: expression-changed
    scope: \"note.txt:3\"
    details:
      new: 3
      oldtext: \"x & y\"
      newtext: \"x + y\"
  - type: identifier-renamed
    scope: \".\"
    details:
      oldname: \"wide\"
      newname: \"broad\"
",
    )
    .unwrap();

    let output = run(&["html", semdif.to_str().unwrap(), html.to_str().unwrap()]);
    let stderr = String::from_utf8(output.stderr).expect("stderr was not utf-8");
    assert!(output.status.success(), "{stderr}");
    assert_eq!(fs::read_to_string(&html).unwrap(), PAGE_WITH_LINES);

    let _ = fs::remove_dir_all(root);
}

#[test]
fn rejects_a_change_the_page_cannot_read() {
    let root = std::env::temp_dir().join(format!("semdiff-html-bad-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let semdif = root.join("out.yml");
    let html = root.join("out.html");
    fs::write(
        &semdif,
        "\
header:
  semdiff: \"0.1.0\"
  timestamp: \"2020-01-01T00:00:00Z\"
  hash: \"sha256\"
  text-encoding: \"utf-8\"
  binary-encoding: \"base64\"
changes:
  - type: line-comment-added
    scope: \".\"
    details:
      line: 1
      text: \"/// note\"
",
    )
    .unwrap();

    let output = run(&["html", semdif.to_str().unwrap(), html.to_str().unwrap()]);
    let stderr = String::from_utf8(output.stderr).expect("stderr was not utf-8");
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stderr, "unknown change type line-comment-added\n");
    assert!(!html.exists());

    let _ = fs::remove_dir_all(root);
}

const PAGE_WITH_LINES: &str = "\
<!DOCTYPE html>
<html lang=\"en\">
<head>
  <meta charset=\"utf-8\">
  <title>semdif</title>
  <style>
    body {
      font-family: sans-serif;
      line-height: 1.4;
      margin: 2rem;
    }
    .overview {
      display: grid;
      grid-template-columns: repeat(3, minmax(0, 1fr));
      column-gap: 2rem;
      align-items: start;
    }
    dl {
      display: grid;
      grid-template-columns: max-content auto;
      gap: 0.25rem 1rem;
    }
    dt {
      font-weight: bold;
    }
    dd {
      margin: 0;
    }
    dl.summary dd {
      text-align: right;
    }
    dl.summary .total {
      border-top: 1px solid #ccc;
      padding-top: 0.25rem;
    }
    dl.legend {
      grid-template-columns: max-content;
      width: max-content;
      gap: 0;
    }
    dl.legend dd {
      padding: 0.25rem 0.5rem;
      border: 1px solid #ccc;
    }
    dl.legend dd + dd {
      margin-top: -1px;
    }
    table {
      border-collapse: collapse;
      width: 100%;
    }
    th, td {
      vertical-align: top;
      width: 50%;
      padding: 0.25rem 0.5rem;
      border: 1px solid #ccc;
    }
    .line-number {
      width: 1%;
      color: #666;
      white-space: nowrap;
    }
    .line-number pre {
      text-align: right;
    }
    pre {
      margin: 0;
      white-space: pre-wrap;
    }
    .line-added,
    .line-removed,
    .line-modified {
      background: #e4d0f8;
    }
    .line-added.comment,
    .line-added.whitespace {
      background: #d8f5d0;
    }
    .line-removed.comment,
    .line-removed.whitespace {
      background: #f8d0d0;
    }
    .line-modified.comment,
    .line-modified.whitespace {
      background: #d0e4f8;
    }
    .named-block-added,
    .whitespace-added {
      background: #d8f5d0;
    }
    .named-block-removed,
    .whitespace-removed {
      background: #f8d0d0;
    }
    .span-changed {
      background: #d0e4f8;
    }
    .line-skipped {
      color: #666;
      background: #f3f3f3;
      text-align: center;
    }
    .line-skipped pre {
      text-align: center;
    }
  </style>
</head>
<body>
  <h1>semdif</h1>
  <div class=\"overview\">
  <section>
    <h2>Header</h2>
    <dl>
      <dt>semdiff</dt>
      <dd>0.1.0</dd>
      <dt>timestamp</dt>
      <dd>2020-01-01, 00:00:00 UTC</dd>
      <dt>hash</dt>
      <dd>sha256</dd>
      <dt>text-encoding</dt>
      <dd>utf-8</dd>
      <dt>binary-encoding</dt>
      <dd>base64</dd>
    </dl>
  </section>
  <section>
    <h2>Summary</h2>
    <dl class=\"summary\">
      <dt>constant-changed</dt>
      <dd>1</dd>
      <dt>expression-changed</dt>
      <dd>1</dd>
      <dt>identifier-renamed</dt>
      <dd>2</dd>
      <dt>line-added</dt>
      <dd>1</dd>
      <dt>line-modified</dt>
      <dd>1</dd>
      <dt>line-removed</dt>
      <dd>1</dd>
      <dt>named-block-added</dt>
      <dd>1</dd>
      <dt>named-block-removed</dt>
      <dd>1</dd>
      <dt class=\"total\">Total changes</dt>
      <dd class=\"total\">9</dd>
    </dl>
  </section>
  <section>
    <h2>Legend</h2>
    <dl class=\"legend\">
      <dd class=\"line-added\">line added, removed or modified</dd>
      <dd class=\"line-added comment\">comment or whitespace line added</dd>
      <dd class=\"line-removed comment\">comment or whitespace line removed</dd>
      <dd class=\"line-modified comment\">comment or whitespace line modified</dd>
      <dd class=\"named-block-added\">named block added</dd>
      <dd class=\"named-block-removed\">named block removed</dd>
      <dd><span class=\"span-changed\">identifier, import, constant, or expression changed</span></dd>
      <dd><span class=\"whitespace-added\">whitespace added</span></dd>
      <dd><span class=\"whitespace-removed\">whitespace removed</span></dd>
      <dd class=\"line-skipped\">skipped lines</dd>
    </dl>
  </section>
  </div>
  <section id=\"file-0\">
    <h2>.</h2>
    <p><a href=\"#file-1\">[next]</a></p>
    <table>
      <thead>
        <tr>
          <th class=\"line-number\">&nbsp;</th>
          <th>original</th>
          <th class=\"line-number\">&nbsp;</th>
          <th>updated</th>
        </tr>
      </thead>
      <tbody>
        <tr>
          <td class=\"line-number\">&nbsp;</td>
          <td class=\"span-changed\" title=\"identifier-renamed&#10;scope: .\"><pre>wide</pre></td>
          <td class=\"line-number\">&nbsp;</td>
          <td class=\"span-changed\" title=\"identifier-renamed&#10;scope: .\"><pre>broad</pre></td>
        </tr>
      </tbody>
    </table>
  </section>
  <section id=\"file-1\">
    <h2>note.txt</h2>
    <p><a href=\"#file-0\">[previous]</a> <a href=\"#file-2\">[next]</a></p>
    <table>
      <thead>
        <tr>
          <th class=\"line-number\">&nbsp;</th>
          <th>original</th>
          <th class=\"line-number\">&nbsp;</th>
          <th>updated</th>
        </tr>
      </thead>
      <tbody>
        <tr>
          <td class=\"line-number\">&nbsp;</td>
          <td>&nbsp;</td>
          <td class=\"line-number\"><pre>1</pre></td>
          <td class=\"line-modified\" title=\"line-modified&#10;scope: note.txt\"><pre>kept secret</pre></td>
        </tr>
        <tr>
          <td class=\"line-number\"><pre>2</pre></td>
          <td class=\"line-removed\" title=\"line-removed&#10;scope: note.txt\"><pre>gone</pre></td>
          <td class=\"line-number\">&nbsp;</td>
          <td>&nbsp;</td>
        </tr>
        <tr>
          <td class=\"line-number\">&nbsp;</td>
          <td>&nbsp;</td>
          <td class=\"line-number\"><pre>2</pre></td>
          <td class=\"line-added\" title=\"line-added&#10;scope: note.txt\"><pre>a &lt; b</pre></td>
        </tr>
        <tr>
          <td class=\"line-number\"><pre>3</pre></td>
          <td class=\"span-changed\" title=\"expression-changed&#10;scope: note.txt:3\"><pre>x &amp; y</pre></td>
          <td class=\"line-number\"><pre>3</pre></td>
          <td class=\"span-changed\" title=\"expression-changed&#10;scope: note.txt:3\"><pre>x + y</pre></td>
        </tr>
      </tbody>
    </table>
  </section>
  <section id=\"file-2\">
    <h2>src/main.rs</h2>
    <p><a href=\"#file-1\">[previous]</a></p>
    <table>
      <thead>
        <tr>
          <th class=\"line-number\">&nbsp;</th>
          <th>original</th>
          <th class=\"line-number\">&nbsp;</th>
          <th>updated</th>
        </tr>
      </thead>
      <tbody>
        <tr>
          <td class=\"line-number\"><pre>1</pre></td>
          <td class=\"span-changed\" title=\"identifier-renamed&#10;scope: src/main.rs:1\"><pre>alpha</pre></td>
          <td class=\"line-number\"><pre>1</pre></td>
          <td class=\"span-changed\" title=\"identifier-renamed&#10;scope: src/main.rs:1\"><pre>beta</pre></td>
        </tr>
        <tr>
          <td class=\"line-number\"><pre>2</pre></td>
          <td class=\"span-changed\" title=\"constant-changed&#10;scope: src/main.rs:2\"><pre>1</pre></td>
          <td class=\"line-number\"><pre>2</pre></td>
          <td class=\"span-changed\" title=\"constant-changed&#10;scope: src/main.rs:2\"><pre>42</pre></td>
        </tr>
        <tr>
          <td class=\"line-number\"><pre>4
5</pre></td>
          <td class=\"named-block-removed\" title=\"named-block-removed&#10;scope: src/main.rs&#10;type: function&#10;name: old\"><pre>fn old() {
}</pre></td>
          <td class=\"line-number\">&nbsp;</td>
          <td>&nbsp;</td>
        </tr>
        <tr>
          <td class=\"line-number\">&nbsp;</td>
          <td>&nbsp;</td>
          <td class=\"line-number\"><pre>6
7</pre></td>
          <td class=\"named-block-added\" title=\"named-block-added&#10;scope: src/main.rs[Count]&#10;type: method&#10;name: step\"><pre>fn step(&amp;self) {
}</pre></td>
        </tr>
      </tbody>
    </table>
  </section>
</body>
</html>
";

#[test]
fn a_dash_reads_the_semdif_and_writes_the_page() {
    let root = std::env::temp_dir().join(format!("semdiff-html-stdio-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let semdif = root.join("out.yml");
    fs::write(&semdif, semdif_with_summary()).unwrap();

    let to_stdout = run(&["html", semdif.to_str().unwrap(), "-"]);
    let stdout = String::from_utf8(to_stdout.stdout).expect("stdout was not utf-8");
    let stderr = String::from_utf8(to_stdout.stderr).expect("stderr was not utf-8");
    assert!(to_stdout.status.success(), "{stderr}");
    assert_eq!(stdout, PAGE_WITH_SUMMARY);

    let html = root.join("from-stdin.html");
    let from_stdin = crate::main::run_with_stdin(
        &["html", "-", html.to_str().unwrap()],
        semdif_with_summary().as_bytes(),
    );
    let stderr = String::from_utf8(from_stdin.stderr).expect("stderr was not utf-8");
    assert!(from_stdin.status.success(), "{stderr}");
    assert_eq!(fs::read_to_string(&html).unwrap(), PAGE_WITH_SUMMARY);

    let _ = fs::remove_dir_all(root);
}

#[test]
fn help_describes_the_html_command() {
    let output = run(&["help"]);
    let stdout = String::from_utf8(output.stdout).expect("stdout was not utf-8");

    assert!(output.status.success());
    assert!(stdout.contains("semdiff html [<original>] <semdif> <output>\n"));
    assert!(stdout.contains("original source directory"));
    assert!(stdout.contains("\n  html\n"));
    assert!(stdout.contains("semdif is missing a header"));
    assert!(!stdout.contains("left column"));
    assert!(!stdout.contains("right column"));
    assert!(!stdout.contains("line modification"));
    assert!(!stdout.contains("light green"));
    assert!(!stdout.contains("light blue"));
}

#[test]
fn rejects_a_missing_semdif_and_a_semdif_without_a_header() {
    let root = std::env::temp_dir().join(format!("semdiff-html-reject-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let missing = root.join("missing.yml");
    let html = root.join("out.html");
    let output = run(&["html", missing.to_str().unwrap(), html.to_str().unwrap()]);
    let stderr = String::from_utf8(output.stderr).expect("stderr was not utf-8");
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stderr, format!("not a file: {}\n", missing.display()));
    assert!(!html.exists());

    let empty = root.join("empty.yml");
    fs::write(&empty, "").unwrap();
    let output = run(&["html", empty.to_str().unwrap(), html.to_str().unwrap()]);
    let stderr = String::from_utf8(output.stderr).expect("stderr was not utf-8");
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stderr, "semdif is missing a header\n");
    assert!(!html.exists());

    let directory = root.join("source");
    fs::create_dir_all(&directory).unwrap();
    let output = run(&["html", directory.to_str().unwrap(), html.to_str().unwrap()]);
    let stderr = String::from_utf8(output.stderr).expect("stderr was not utf-8");
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stderr, format!("not a file: {}\n", directory.display()));

    let _ = fs::remove_dir_all(root);
}

#[test]
fn shows_the_values_written_by_a_comparison() {
    let root = std::env::temp_dir().join(format!("semdiff-html-compare-{}", std::process::id()));
    let left = root.join("left");
    let right = root.join("right");
    fs::create_dir_all(&left).unwrap();
    fs::create_dir_all(&right).unwrap();
    fs::write(left.join("note.txt"), "old\n").unwrap();
    fs::write(right.join("note.txt"), "new\n").unwrap();
    let semdif = root.join("out.yml");
    let html = root.join("out.html");

    let compared = run(&[
        left.to_str().unwrap(),
        right.to_str().unwrap(),
        semdif.to_str().unwrap(),
    ]);
    let stderr = String::from_utf8(compared.stderr).expect("stderr was not utf-8");
    assert!(compared.status.success(), "{stderr}");

    let shown = run(&["html", semdif.to_str().unwrap(), html.to_str().unwrap()]);
    let stderr = String::from_utf8(shown.stderr).expect("stderr was not utf-8");
    assert!(shown.status.success(), "{stderr}");

    let document = fs::read_to_string(&semdif).unwrap();
    let page = fs::read_to_string(&html).unwrap();
    for key in [
        "semdiff",
        "timestamp",
        "hash",
        "text-encoding",
        "binary-encoding",
    ] {
        let recorded = section_value(&document, key);
        let value = if key == "timestamp" {
            let (date, rest) = recorded.split_once('T').expect("date");
            let clock = rest.strip_suffix('Z').expect("utc");
            format!("{date}, {clock} UTC")
        } else {
            recorded
        };
        let field = format!("<dt>{key}</dt>\n      <dd>{value}</dd>");
        assert!(page.contains(&field), "{field}\n{page}");
    }
    let changes = section_value(&document, "changes");
    let total =
        format!("<dt class=\"total\">Total changes</dt>\n      <dd class=\"total\">{changes}</dd>");
    assert!(page.contains(&total), "{total}\n{page}");
    for key in ["files", "lines-added", "lines-removed"] {
        let field = format!("<dt>{key}</dt>");
        assert!(!page.contains(&field), "{field}\n{page}");
    }
    for (kind, count) in change_type_counts(&document) {
        let field = format!("<dt>{kind}</dt>\n      <dd>{count}</dd>");
        assert!(page.contains(&field), "{field}\n{page}");
    }

    let _ = fs::remove_dir_all(root);
}

#[test]
fn shows_a_renamed_file_and_a_deleted_file_without_painting_them() {
    let root = std::env::temp_dir().join(format!("semdiff-html-files-{}", std::process::id()));
    let left = root.join("left");
    let right = root.join("right");
    fs::create_dir_all(&left).unwrap();
    fs::create_dir_all(&right).unwrap();
    fs::write(left.join("gone.txt"), "removed line\n").unwrap();
    fs::write(left.join("quote.txt"), "same bytes\n").unwrap();
    fs::write(left.join("note.txt"), "before\n").unwrap();
    fs::write(right.join("quotation.txt"), "same bytes\n").unwrap();
    fs::write(right.join("note.txt"), "after\n").unwrap();
    let semdif = root.join("out.yml");
    let html = root.join("out.html");

    let compared = run(&[
        left.to_str().unwrap(),
        right.to_str().unwrap(),
        semdif.to_str().unwrap(),
    ]);
    let stderr = String::from_utf8(compared.stderr).expect("stderr was not utf-8");
    assert!(compared.status.success(), "{stderr}");
    let document = fs::read_to_string(&semdif).unwrap();
    assert!(document.contains("type: file-renamed\n"), "{document}");
    assert!(document.contains("type: file-deleted\n"), "{document}");

    let shown = run(&[
        "html",
        left.to_str().unwrap(),
        semdif.to_str().unwrap(),
        html.to_str().unwrap(),
    ]);
    let stderr = String::from_utf8(shown.stderr).expect("stderr was not utf-8");
    assert!(shown.status.success(), "{stderr}");
    let page = fs::read_to_string(&html).unwrap();
    for (kind, count) in change_type_counts(&document) {
        let field = format!("<dt>{kind}</dt>\n      <dd>{count}</dd>");
        assert!(page.contains(&field), "{field}\n{page}");
    }
    assert!(page.contains("<h2>note.txt</h2>"), "{page}");
    assert!(page.contains("<pre>before</pre>"), "{page}");
    assert!(page.contains("<pre>after</pre>"), "{page}");
    assert!(!page.contains("<h2>gone.txt</h2>"), "{page}");
    assert!(!page.contains("<h2>quote.txt</h2>"), "{page}");
    assert!(!page.contains("<h2>quotation.txt</h2>"), "{page}");
    assert!(!page.contains("<pre>removed line</pre>"), "{page}");
    assert!(!page.contains("<pre>same bytes</pre>"), "{page}");

    let _ = fs::remove_dir_all(root);
}

/// How many records of each type the semdif's changes section holds.
fn change_type_counts(document: &str) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    let mut in_changes = false;
    for line in document.lines() {
        if line.trim() == "changes:" {
            in_changes = true;
            continue;
        }
        if !in_changes {
            continue;
        }
        let Some(rest) = line.trim().strip_prefix("- type:") else {
            continue;
        };
        let kind = rest.trim().trim_matches('"').to_string();
        *counts.entry(kind).or_insert(0) += 1;
    }
    counts
}

fn section_value(document: &str, key: &str) -> String {
    let prefix = format!("{key}:");
    for line in document.lines() {
        if line.trim() == "changes:" {
            break;
        }
        let Some(rest) = line.trim().strip_prefix(&prefix) else {
            continue;
        };
        return rest.trim().trim_matches('"').to_string();
    }
    panic!("missing {key} in {document}");
}

#[test]
fn rejects_html_combined_with_apply_or_the_wrong_number_of_paths() {
    let usage = run(&["html"]);
    assert_eq!(usage.status.code(), Some(2));

    let one_path = run(&["html", "out.yml"]);
    assert_eq!(one_path.status.code(), Some(2));

    let dashed = run(&["--html", "out.yml", "out.html"]);
    assert_eq!(dashed.status.code(), Some(2));

    let with_apply = run(&["html", "--apply", "out.yml", "source"]);
    assert_eq!(with_apply.status.code(), Some(2));

    let with_ignore = run(&["html", "--ignore=skip.txt", "out.yml", "out.html"]);
    assert_eq!(with_ignore.status.code(), Some(2));

    let four_paths = run(&["html", "old", "out.yml", "out.html", "extra"]);
    assert_eq!(four_paths.status.code(), Some(2));
}

#[test]
fn reads_the_old_line_around_a_replaced_span() {
    let root = std::env::temp_dir().join(format!("semdiff-html-old-{}", std::process::id()));
    let original = root.join("old");
    fs::create_dir_all(original.join("src")).unwrap();
    fs::write(original.join("src/main.rs"), "    let alpha = 1;\n").unwrap();
    let semdif = root.join("out.yml");
    let html = root.join("out.html");
    fs::write(&semdif, SPAN_SEMDIF).unwrap();

    let with_original = run(&[
        "html",
        original.to_str().unwrap(),
        semdif.to_str().unwrap(),
        html.to_str().unwrap(),
    ]);
    let stderr = String::from_utf8(with_original.stderr).expect("stderr was not utf-8");
    assert!(with_original.status.success(), "{stderr}");
    let page = fs::read_to_string(&html).unwrap();
    assert!(page.contains(
        "<td class=\"line-number\"><pre>1</pre></td>\n          <td><pre>    let <span class=\"span-changed\" title=\"identifier-renamed&#10;scope: src/main.rs:1\">alpha</span> = 1;</pre></td>\n          <td class=\"line-number\"><pre>1</pre></td>\n          <td><pre>    let <span class=\"span-changed\" title=\"identifier-renamed&#10;scope: src/main.rs:1\">beta</span> = 1;</pre></td>"
    ), "{page}");
    assert!(page.contains(
        "<td class=\"line-number\"><pre>1</pre></td>\n          <td><pre>    let alpha = <span class=\"span-changed\" title=\"constant-changed&#10;scope: src/main.rs:1\">1</span>;</pre></td>\n          <td class=\"line-number\"><pre>1</pre></td>\n          <td><pre>    let alpha = <span class=\"span-changed\" title=\"constant-changed&#10;scope: src/main.rs:1\">42</span>;</pre></td>"
    ), "{page}");
    assert!(page.contains(
        "<td class=\"line-number\"><pre>1</pre></td>\n          <td><pre>    <span class=\"span-changed\" title=\"expression-changed&#10;scope: src/main.rs:1\">let</span> alpha = 1;</pre></td>\n          <td class=\"line-number\"><pre>1</pre></td>\n          <td><pre>    <span class=\"span-changed\" title=\"expression-changed&#10;scope: src/main.rs:1\">let mut</span> alpha = 1;</pre></td>"
    ), "{page}");
    assert!(!page.contains("<td class=\"span-changed\""), "{page}");

    let piece_only = run(&["html", semdif.to_str().unwrap(), html.to_str().unwrap()]);
    let stderr = String::from_utf8(piece_only.stderr).expect("stderr was not utf-8");
    assert!(piece_only.status.success(), "{stderr}");
    let page = fs::read_to_string(&html).unwrap();
    assert!(
        page.contains("<td class=\"span-changed\" title=\"identifier-renamed&#10;scope: src/main.rs:1\"><pre>alpha</pre></td>"),
        "{page}"
    );
    assert!(
        !page.contains("<span class=\"span-changed\" title="),
        "{page}"
    );

    let _ = fs::remove_dir_all(root);
}

#[test]
fn shows_a_directory_rename_on_each_line_that_uses_the_name() {
    let root = std::env::temp_dir().join(format!("semdiff-html-dir-{}", std::process::id()));
    let original = root.join("old");
    fs::create_dir_all(original.join("src")).unwrap();
    fs::write(
        original.join("src/main.rs"),
        "fn fibonacci(n: u32) -> u64 {\n    fibonacci(n)\n}\n",
    )
    .unwrap();
    fs::write(original.join("src/report.rs"), "super::fibonacci(n)\n").unwrap();
    fs::write(original.join("src/note.txt"), "fibonacci\n").unwrap();
    fs::write(original.join("top.rs"), "fn fibonacci() {}\n").unwrap();
    let semdif = root.join("out.yml");
    let html = root.join("out.html");
    fs::write(
        &semdif,
        "\
header:
  semdiff: \"0.1.0\"
  timestamp: \"2020-01-01T00:00:00Z\"
  hash: \"sha256\"
  text-encoding: \"utf-8\"
  binary-encoding: \"base64\"
changes:
  - type: identifier-renamed
    scope: \"src\"
    details:
      oldname: \"fibonacci\"
      newname: \"fib\"
",
    )
    .unwrap();

    let with_original = run(&[
        "html",
        original.to_str().unwrap(),
        semdif.to_str().unwrap(),
        html.to_str().unwrap(),
    ]);
    let stderr = String::from_utf8(with_original.stderr).expect("stderr was not utf-8");
    assert!(with_original.status.success(), "{stderr}");
    let page = fs::read_to_string(&html).unwrap();
    assert!(page.contains("<h2>src/main.rs</h2>"), "{page}");
    assert!(page.contains(
        "<td class=\"line-number\"><pre>1</pre></td>\n          <td><pre>fn <span class=\"span-changed\" title=\"identifier-renamed&#10;scope: src\">fibonacci</span>(n: u32) -&gt; u64 {</pre></td>\n          <td class=\"line-number\"><pre>1</pre></td>\n          <td><pre>fn <span class=\"span-changed\" title=\"identifier-renamed&#10;scope: src\">fib</span>(n: u32) -&gt; u64 {</pre></td>"
    ), "{page}");
    assert!(page.contains(
        "<td class=\"line-number\"><pre>2</pre></td>\n          <td><pre>    <span class=\"span-changed\" title=\"identifier-renamed&#10;scope: src\">fibonacci</span>(n)</pre></td>\n          <td class=\"line-number\"><pre>2</pre></td>\n          <td><pre>    <span class=\"span-changed\" title=\"identifier-renamed&#10;scope: src\">fib</span>(n)</pre></td>"
    ), "{page}");
    assert!(page.contains("<h2>src/report.rs</h2>"), "{page}");
    assert!(page.contains(
        "<td class=\"line-number\"><pre>1</pre></td>\n          <td><pre>super::<span class=\"span-changed\" title=\"identifier-renamed&#10;scope: src\">fibonacci</span>(n)</pre></td>\n          <td class=\"line-number\"><pre>1</pre></td>\n          <td><pre>super::<span class=\"span-changed\" title=\"identifier-renamed&#10;scope: src\">fib</span>(n)</pre></td>"
    ), "{page}");
    assert!(!page.contains("<h2>src</h2>"), "{page}");
    assert!(!page.contains("note.txt"), "{page}");
    assert!(!page.contains("top.rs"), "{page}");

    let names_only = run(&["html", semdif.to_str().unwrap(), html.to_str().unwrap()]);
    let stderr = String::from_utf8(names_only.stderr).expect("stderr was not utf-8");
    assert!(names_only.status.success(), "{stderr}");
    let page = fs::read_to_string(&html).unwrap();
    assert!(page.contains("<h2>src</h2>"), "{page}");
    assert!(
        page.contains("<td class=\"span-changed\" title=\"identifier-renamed&#10;scope: src\"><pre>fibonacci</pre></td>"),
        "{page}"
    );
    assert!(
        page.contains("<td class=\"span-changed\" title=\"identifier-renamed&#10;scope: src\"><pre>fib</pre></td>"),
        "{page}"
    );
    assert!(!page.contains("src/main.rs"), "{page}");

    let _ = fs::remove_dir_all(root);
}

#[test]
fn lists_an_early_addition_before_a_later_renamed_line() {
    let root = std::env::temp_dir().join(format!("semdiff-html-order-{}", std::process::id()));
    let original = root.join("old");
    fs::create_dir_all(original.join("src")).unwrap();
    fs::write(
        original.join("src/main.rs"),
        "fn fibonacci() {}\nkept\nfibonacci()\n",
    )
    .unwrap();
    let semdif = root.join("out.yml");
    let html = root.join("out.html");
    fs::write(
        &semdif,
        "\
header:
  semdiff: \"0.1.0\"
  timestamp: \"2020-01-01T00:00:00Z\"
  hash: \"sha256\"
  text-encoding: \"utf-8\"
  binary-encoding: \"base64\"
changes:
  - type: identifier-renamed
    scope: \"src\"
    details:
      oldname: \"fibonacci\"
      newname: \"fib\"
  - type: line-added
    scope: \"src/main.rs\"
    details:
      old: 2
      lines: +1
      new: 2
      text: \"// Print Fibonacci numbers.\"
      isComment: true
",
    )
    .unwrap();

    let output = run(&[
        "html",
        original.to_str().unwrap(),
        semdif.to_str().unwrap(),
        html.to_str().unwrap(),
    ]);
    let stderr = String::from_utf8(output.stderr).expect("stderr was not utf-8");
    assert!(output.status.success(), "{stderr}");
    let page = fs::read_to_string(&html).unwrap();
    let first = page.find("fn <span").expect("first line");
    let added = page
        .find("// Print Fibonacci numbers.")
        .expect("added line");
    let call = page.rfind("fibonacci</span>()").expect("later call");
    assert!(first < added, "{page}");
    assert!(added < call, "{page}");
    assert!(
        page.contains("class=\"line-added comment\" title=\"line-added&#10;scope: src/main.rs&#10;is comment\""),
        "{page}"
    );

    let _ = fs::remove_dir_all(root);
}

#[test]
fn abbreviates_a_long_run_of_unchanged_lines() {
    let root = std::env::temp_dir().join(format!("semdiff-html-context-{}", std::process::id()));
    let original = root.join("old");
    fs::create_dir_all(&original).unwrap();
    fs::write(
        original.join("note.txt"),
        "\
HEAD
one
two
three
four
MID
five
six
seven
eight
nine
TAIL
alpha
bravo
charlie
delta
echo
foxtrot
",
    )
    .unwrap();
    let semdif = root.join("out.yml");
    let html = root.join("out.html");
    fs::write(
        &semdif,
        "\
header:
  semdiff: \"0.1.0\"
  timestamp: \"2020-01-01T00:00:00Z\"
  hash: \"sha256\"
  text-encoding: \"utf-8\"
  binary-encoding: \"base64\"
changes:
  - type: line-removed
    scope: \"note.txt\"
    details:
      old: 1
      lines: -1
      new: 1
      text: \"HEAD\"
  - type: line-removed
    scope: \"note.txt\"
    details:
      old: 6
      lines: -1
      new: 5
      text: \"MID\"
  - type: line-removed
    scope: \"note.txt\"
    details:
      old: 12
      lines: -1
      new: 10
      text: \"TAIL\"
",
    )
    .unwrap();

    let with_original = run(&[
        "html",
        original.to_str().unwrap(),
        semdif.to_str().unwrap(),
        html.to_str().unwrap(),
    ]);
    let stderr = String::from_utf8(with_original.stderr).expect("stderr was not utf-8");
    assert!(with_original.status.success(), "{stderr}");
    let page = fs::read_to_string(&html).unwrap();
    for line in [
        "one", "two", "three", "four", "five", "six", "eight", "nine", "alpha", "bravo", "echo",
        "foxtrot",
    ] {
        assert!(
            page.contains(&format!("<pre>{line}</pre>")),
            "{line}\n{page}"
        );
    }
    assert!(page.contains("1 unchanged line skipped"), "{page}");
    assert!(page.contains("2 unchanged lines skipped"), "{page}");
    assert!(!page.contains("<pre>seven</pre>"), "{page}");
    assert!(!page.contains("<pre>charlie</pre>"), "{page}");
    assert!(!page.contains("<pre>delta</pre>"), "{page}");
    let one = page.find("<pre>one</pre>").unwrap();
    let four = page.find("<pre>four</pre>").unwrap();
    let five = page.find("<pre>five</pre>").unwrap();
    let skipped = page.find("1 unchanged line skipped").unwrap();
    let nine = page.find("<pre>nine</pre>").unwrap();
    let alpha = page.find("<pre>alpha</pre>").unwrap();
    let skipped_two = page.find("2 unchanged lines skipped").unwrap();
    let foxtrot = page.find("<pre>foxtrot</pre>").unwrap();
    assert!(
        one < four && four < five && five < skipped && skipped < nine,
        "{page}"
    );
    assert!(
        nine < alpha && alpha < skipped_two && skipped_two < foxtrot,
        "{page}"
    );

    let names_only = run(&["html", semdif.to_str().unwrap(), html.to_str().unwrap()]);
    let stderr = String::from_utf8(names_only.stderr).expect("stderr was not utf-8");
    assert!(names_only.status.success(), "{stderr}");
    let page = fs::read_to_string(&html).unwrap();
    assert!(!page.contains("unchanged line"), "{page}");
    assert!(!page.contains("<pre>one</pre>"), "{page}");

    let _ = fs::remove_dir_all(root);
}

#[test]
fn marks_a_whole_constant_and_leaves_shared_digits_out_of_the_rest_of_the_line() {
    let root = std::env::temp_dir().join(format!("semdiff-html-const-{}", std::process::id()));
    let original = root.join("old");
    fs::create_dir_all(original.join("src")).unwrap();
    fs::write(
        original.join("src/main.rs"),
        "let ready = true;\nconst LIMIT: usize = 10;\n",
    )
    .unwrap();
    let semdif = root.join("out.yml");
    let html = root.join("out.html");
    fs::write(
        &semdif,
        "\
header:
  semdiff: \"0.1.0\"
  timestamp: \"2020-01-01T00:00:00Z\"
  hash: \"sha256\"
  text-encoding: \"utf-8\"
  binary-encoding: \"base64\"
changes:
  - type: constant-changed
    scope: \"src/main.rs:1\"
    details:
      new: 1
      oldvalue: \"true\"
      newvalue: \"false\"
  - type: constant-changed
    scope: \"src/main.rs:2\"
    details:
      new: 2
      oldvalue: \"10\"
      newvalue: \"20\"
",
    )
    .unwrap();

    let output = run(&[
        "html",
        original.to_str().unwrap(),
        semdif.to_str().unwrap(),
        html.to_str().unwrap(),
    ]);
    let stderr = String::from_utf8(output.stderr).expect("stderr was not utf-8");
    assert!(output.status.success(), "{stderr}");
    let page = fs::read_to_string(&html).unwrap();
    assert!(page.contains(
        "<td class=\"line-number\"><pre>1</pre></td>\n          <td><pre>let ready = <span class=\"span-changed\" title=\"constant-changed&#10;scope: src/main.rs:1\">true</span>;</pre></td>\n          <td class=\"line-number\"><pre>1</pre></td>\n          <td><pre>let ready = <span class=\"span-changed\" title=\"constant-changed&#10;scope: src/main.rs:1\">false</span>;</pre></td>"
    ), "{page}");
    assert!(page.contains(
        "<td class=\"line-number\"><pre>2</pre></td>\n          <td><pre>const LIMIT: usize = <span class=\"span-changed\" title=\"constant-changed&#10;scope: src/main.rs:2\">10</span>;</pre></td>\n          <td class=\"line-number\"><pre>2</pre></td>\n          <td><pre>const LIMIT: usize = <span class=\"span-changed\" title=\"constant-changed&#10;scope: src/main.rs:2\">20</span>;</pre></td>"
    ), "{page}");
    assert!(!page.contains(">1</span>0;"), "{page}");
    assert!(!page.contains(">20</span>0;"), "{page}");
    assert!(!page.contains(">tru</span>"), "{page}");
    assert!(!page.contains("falsee"), "{page}");

    let _ = fs::remove_dir_all(root);
}

#[test]
fn leaves_the_assignment_before_an_expression_unmarked() {
    let root = std::env::temp_dir().join(format!("semdiff-html-expr-{}", std::process::id()));
    let original = root.join("old");
    fs::create_dir_all(original.join("src")).unwrap();
    fs::write(
        original.join("src/main.rs"),
        "    let path = \"src/main.rs\".to_string();\n",
    )
    .unwrap();
    let semdif = root.join("out.yml");
    let html = root.join("out.html");
    fs::write(
        &semdif,
        "\
header:
  semdiff: \"0.1.0\"
  timestamp: \"2020-01-01T00:00:00Z\"
  hash: \"sha256\"
  text-encoding: \"utf-8\"
  binary-encoding: \"base64\"
changes:
  - type: expression-changed
    scope: \"src/main.rs:1\"
    details:
      new: 1
      oldtext: \" = \\\"src/main.rs\\\".to_string();\"
      newtext: \" = Scope::file(\\\"src/main.rs\\\");\"
",
    )
    .unwrap();

    let output = run(&[
        "html",
        original.to_str().unwrap(),
        semdif.to_str().unwrap(),
        html.to_str().unwrap(),
    ]);
    let stderr = String::from_utf8(output.stderr).expect("stderr was not utf-8");
    assert!(output.status.success(), "{stderr}");
    let page = fs::read_to_string(&html).unwrap();
    assert!(page.contains(
        "<td class=\"line-number\"><pre>1</pre></td>\n          <td><pre>    let path = <span class=\"span-changed\" title=\"expression-changed&#10;scope: src/main.rs:1\">&quot;src/main.rs&quot;.to_string();</span></pre></td>\n          <td class=\"line-number\"><pre>1</pre></td>\n          <td><pre>    let path = <span class=\"span-changed\" title=\"expression-changed&#10;scope: src/main.rs:1\">Scope::file(&quot;src/main.rs&quot;);</span></pre></td>"
    ), "{page}");
    assert!(!page.contains("span-changed\"> = "), "{page}");

    let _ = fs::remove_dir_all(root);
}

#[test]
fn shows_the_old_lines_of_a_moved_file() {
    let root = std::env::temp_dir().join(format!("semdiff-html-move-{}", std::process::id()));
    let original = root.join("old");
    fs::create_dir_all(original.join("moved-from")).unwrap();
    fs::write(original.join("moved-from/kept.txt"), "alpha\ndelta\n").unwrap();
    let semdif = root.join("out.yml");
    let html = root.join("out.html");
    fs::write(
        &semdif,
        "\
header:
  semdiff: \"0.1.0\"
  timestamp: \"2020-01-01T00:00:00Z\"
  hash: \"sha256\"
  text-encoding: \"utf-8\"
  binary-encoding: \"base64\"
changes:
  - type: file-moved
    scope: \".\"
    details:
      from: \"moved-from/kept.txt\"
      to: \"moved-to/kept.txt\"
      hash: \"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\"
  - type: line-modified
    scope: \"moved-to/kept.txt\"
    details:
      old: 2
      lines: +0
      new: 2
      text: \"epsilon\"
",
    )
    .unwrap();

    let output = run(&[
        "html",
        original.to_str().unwrap(),
        semdif.to_str().unwrap(),
        html.to_str().unwrap(),
    ]);
    let stderr = String::from_utf8(output.stderr).expect("stderr was not utf-8");
    assert!(output.status.success(), "{stderr}");
    let page = fs::read_to_string(&html).unwrap();
    assert!(page.contains("<h2>moved-to/kept.txt</h2>"), "{page}");
    assert!(!page.contains("[previous]"), "{page}");
    assert!(!page.contains("[next]"), "{page}");
    assert!(page.contains(
        "<td class=\"line-number\"><pre>1</pre></td>\n          <td class=\"line-unchanged\"><pre>alpha</pre></td>\n          <td class=\"line-number\"><pre>1</pre></td>\n          <td class=\"line-unchanged\"><pre>alpha</pre></td>"
    ), "{page}");
    assert!(page.contains(
        "<td class=\"line-number\"><pre>2</pre></td>\n          <td class=\"line-modified\" title=\"line-modified&#10;scope: moved-to/kept.txt\"><pre>delta</pre></td>\n          <td class=\"line-number\"><pre>2</pre></td>\n          <td class=\"line-modified\" title=\"line-modified&#10;scope: moved-to/kept.txt\"><pre>epsilon</pre></td>"
    ), "{page}");

    let _ = fs::remove_dir_all(root);
}

#[test]
fn shows_a_modified_line_from_the_old_source() {
    let root = std::env::temp_dir().join(format!("semdiff-html-mod-{}", std::process::id()));
    let original = root.join("old");
    fs::create_dir_all(original.join("src")).unwrap();
    fs::write(
        original.join("src/main.rs"),
        "let value = 1;\n    let trailing = 1;\nfirst\nsecond\n",
    )
    .unwrap();
    let semdif = root.join("out.yml");
    let html = root.join("out.html");
    fs::write(
        &semdif,
        "\
header:
  semdiff: \"0.1.0\"
  timestamp: \"2020-01-01T00:00:00Z\"
  hash: \"sha256\"
  text-encoding: \"utf-8\"
  binary-encoding: \"base64\"
changes:
  - type: line-modified
    scope: \"src/main.rs\"
    details:
      old: 1
      lines: +0
      new: 1
      text: \"    let value = 1;\"
      isWhitespace: true
  - type: line-modified
    scope: \"src/main.rs\"
    details:
      old: 2
      lines: +0
      new: 2
      text: \"    let trailing = 1; \"
      isWhitespace: true
  - type: line-modified
    scope: \"src/main.rs\"
    details:
      old: 3
      lines: +0
      new: 3
      text: \"alpha\\nbeta\"
",
    )
    .unwrap();

    let with_original = run(&[
        "html",
        original.to_str().unwrap(),
        semdif.to_str().unwrap(),
        html.to_str().unwrap(),
    ]);
    let stderr = String::from_utf8(with_original.stderr).expect("stderr was not utf-8");
    assert!(with_original.status.success(), "{stderr}");
    let page = fs::read_to_string(&html).unwrap();
    assert!(page.contains(
        "<td class=\"line-number\"><pre>1</pre></td>\n          <td class=\"line-modified whitespace\" title=\"line-modified&#10;scope: src/main.rs&#10;is whitespace\"><pre>let value = 1;</pre></td>\n          <td class=\"line-number\"><pre>1</pre></td>\n          <td class=\"line-modified whitespace\" title=\"line-modified&#10;scope: src/main.rs&#10;is whitespace\"><pre>    let value = 1;</pre></td>"
    ), "{page}");
    assert!(page.contains(
        "<td class=\"line-number\"><pre>2</pre></td>\n          <td class=\"line-modified whitespace\" title=\"line-modified&#10;scope: src/main.rs&#10;is whitespace\"><pre>    let trailing = 1;</pre></td>\n          <td class=\"line-number\"><pre>2</pre></td>\n          <td class=\"line-modified whitespace\" title=\"line-modified&#10;scope: src/main.rs&#10;is whitespace\"><pre>    let trailing = 1; </pre></td>"
    ), "{page}");
    assert!(page.contains(
        "<td class=\"line-number\"><pre>3\n4</pre></td>\n          <td class=\"line-modified\" title=\"line-modified&#10;scope: src/main.rs\"><pre>first\nsecond</pre></td>\n          <td class=\"line-number\"><pre>3\n4</pre></td>\n          <td class=\"line-modified\" title=\"line-modified&#10;scope: src/main.rs\"><pre>alpha\nbeta</pre></td>"
    ), "{page}");

    let new_only = run(&["html", semdif.to_str().unwrap(), html.to_str().unwrap()]);
    let stderr = String::from_utf8(new_only.stderr).expect("stderr was not utf-8");
    assert!(new_only.status.success(), "{stderr}");
    let page = fs::read_to_string(&html).unwrap();
    assert!(page.contains(
        "<td class=\"line-number\">&nbsp;</td>\n          <td>&nbsp;</td>\n          <td class=\"line-number\"><pre>1</pre></td>\n          <td class=\"line-modified whitespace\" title=\"line-modified&#10;scope: src/main.rs&#10;is whitespace\"><pre>    let value = 1;</pre></td>"
    ), "{page}");
    assert!(!page.contains("<pre>let value = 1;</pre>"), "{page}");

    fs::write(original.join("src/main.rs"), "only one\n").unwrap();
    let missing = run(&[
        "html",
        original.to_str().unwrap(),
        semdif.to_str().unwrap(),
        html.to_str().unwrap(),
    ]);
    let stderr = String::from_utf8(missing.stderr).expect("stderr was not utf-8");
    assert_eq!(missing.status.code(), Some(1));
    assert!(stderr.contains("outside src/main.rs"), "{stderr}");

    let _ = fs::remove_dir_all(root);
}

#[test]
fn reads_every_line_of_a_renamed_span() {
    let root = std::env::temp_dir().join(format!("semdiff-html-span-{}", std::process::id()));
    let original = root.join("old");
    fs::create_dir_all(original.join("src")).unwrap();
    fs::write(original.join("src/main.rs"), "alpha\nkeep\nalpha\n").unwrap();
    let semdif = root.join("out.yml");
    let html = root.join("out.html");
    fs::write(
        &semdif,
        "\
header:
  semdiff: \"0.1.0\"
  timestamp: \"2020-01-01T00:00:00Z\"
  hash: \"sha256\"
  text-encoding: \"utf-8\"
  binary-encoding: \"base64\"
changes:
  - type: identifier-renamed
    scope: \"src/main.rs:1-3\"
    details:
      oldname: \"alpha\"
      newname: \"beta\"
",
    )
    .unwrap();

    let output = run(&[
        "html",
        original.to_str().unwrap(),
        semdif.to_str().unwrap(),
        html.to_str().unwrap(),
    ]);
    let stderr = String::from_utf8(output.stderr).expect("stderr was not utf-8");
    assert!(output.status.success(), "{stderr}");
    let page = fs::read_to_string(&html).unwrap();
    assert!(page.contains(
        "<td class=\"line-number\"><pre>1\n2\n3</pre></td>\n          <td><pre><span class=\"span-changed\" title=\"identifier-renamed&#10;scope: src/main.rs:1-3\">alpha</span>\nkeep\n<span class=\"span-changed\" title=\"identifier-renamed&#10;scope: src/main.rs:1-3\">alpha</span></pre></td>"
    ), "{page}");
    assert!(page.contains(
        "<td class=\"line-number\"><pre>1\n2\n3</pre></td>\n          <td><pre><span class=\"span-changed\" title=\"identifier-renamed&#10;scope: src/main.rs:1-3\">beta</span>\nkeep\n<span class=\"span-changed\" title=\"identifier-renamed&#10;scope: src/main.rs:1-3\">beta</span></pre></td>"
    ), "{page}");

    let _ = fs::remove_dir_all(root);
}

#[test]
fn shows_a_new_line_number_that_differs_from_the_old() {
    let root = std::env::temp_dir().join(format!("semdiff-html-moved-{}", std::process::id()));
    let original = root.join("old");
    fs::create_dir_all(original.join("src")).unwrap();
    fs::write(original.join("src/main.rs"), "alpha\n").unwrap();
    let semdif = root.join("out.yml");
    let html = root.join("out.html");
    fs::write(
        &semdif,
        "\
header:
  semdiff: \"0.1.0\"
  timestamp: \"2020-01-01T00:00:00Z\"
  hash: \"sha256\"
  text-encoding: \"utf-8\"
  binary-encoding: \"base64\"
changes:
  - type: identifier-renamed
    scope: \"src/main.rs:1\"
    details:
      new: 4
      oldname: \"alpha\"
      newname: \"beta\"
",
    )
    .unwrap();

    let output = run(&[
        "html",
        original.to_str().unwrap(),
        semdif.to_str().unwrap(),
        html.to_str().unwrap(),
    ]);
    let stderr = String::from_utf8(output.stderr).expect("stderr was not utf-8");
    assert!(output.status.success(), "{stderr}");
    let page = fs::read_to_string(&html).unwrap();
    assert!(page.contains(
        "<td class=\"line-number\"><pre>1</pre></td>\n          <td><pre><span class=\"span-changed\" title=\"identifier-renamed&#10;scope: src/main.rs:1\">alpha</span></pre></td>\n          <td class=\"line-number\"><pre>4</pre></td>\n          <td><pre><span class=\"span-changed\" title=\"identifier-renamed&#10;scope: src/main.rs:1\">beta</span></pre></td>"
    ), "{page}");

    let _ = fs::remove_dir_all(root);
}

#[test]
fn rejects_an_old_source_that_does_not_hold_the_line() {
    let root = std::env::temp_dir().join(format!("semdiff-html-miss-{}", std::process::id()));
    let original = root.join("old");
    fs::create_dir_all(original.join("src")).unwrap();
    fs::write(original.join("src/main.rs"), "fn main() {}\n").unwrap();
    let semdif = root.join("out.yml");
    let html = root.join("out.html");
    fs::write(&semdif, SPAN_SEMDIF).unwrap();

    let missing = run(&[
        "html",
        original.to_str().unwrap(),
        semdif.to_str().unwrap(),
        html.to_str().unwrap(),
    ]);
    let stderr = String::from_utf8(missing.stderr).expect("stderr was not utf-8");
    assert_eq!(missing.status.code(), Some(1));
    assert!(stderr.contains("does not occur once"), "{stderr}");
    assert!(!html.exists());

    let not_a_directory = run(&[
        "html",
        semdif.to_str().unwrap(),
        semdif.to_str().unwrap(),
        html.to_str().unwrap(),
    ]);
    let stderr = String::from_utf8(not_a_directory.stderr).expect("stderr was not utf-8");
    assert_eq!(not_a_directory.status.code(), Some(1));
    assert!(stderr.contains("not a directory"), "{stderr}");

    let _ = fs::remove_dir_all(root);
}

const SPAN_SEMDIF: &str = "\
header:
  semdiff: \"0.1.0\"
  timestamp: \"2020-01-01T00:00:00Z\"
  hash: \"sha256\"
  text-encoding: \"utf-8\"
  binary-encoding: \"base64\"
changes:
  - type: identifier-renamed
    scope: \"src/main.rs:1\"
    details:
      new: 1
      oldname: \"alpha\"
      newname: \"beta\"
  - type: constant-changed
    scope: \"src/main.rs:1\"
    details:
      new: 1
      oldvalue: \"1\"
      newvalue: \"42\"
  - type: expression-changed
    scope: \"src/main.rs:1\"
    details:
      new: 1
      oldtext: \"let\"
      newtext: \"let mut\"
";

#[test]
fn marks_inserted_and_removed_whitespace_inside_the_old_line() {
    let root = std::env::temp_dir().join(format!("semdiff-html-ws-{}", std::process::id()));
    let original = root.join("old");
    fs::create_dir_all(original.join("src")).unwrap();
    fs::write(
        original.join("src/main.rs"),
        "let value = 1;\n    let value = 1;\n",
    )
    .unwrap();
    let semdif = root.join("out.yml");
    let html = root.join("out.html");
    fs::write(
        &semdif,
        "\
header:
  semdiff: \"0.1.0\"
  timestamp: \"2020-01-01T00:00:00Z\"
  hash: \"sha256\"
  text-encoding: \"utf-8\"
  binary-encoding: \"base64\"
changes:
  - type: whitespace-added
    scope: \"src/main.rs:1\"
    details:
      new: 1
      start: 4
      text: \" \"
  - type: whitespace-removed
    scope: \"src/main.rs:2\"
    details:
      new: 2
      start: 0
      count: 4
",
    )
    .unwrap();

    let with_original = run(&[
        "html",
        original.to_str().unwrap(),
        semdif.to_str().unwrap(),
        html.to_str().unwrap(),
    ]);
    let stderr = String::from_utf8(with_original.stderr).expect("stderr was not utf-8");
    assert!(with_original.status.success(), "{stderr}");
    let page = fs::read_to_string(&html).unwrap();
    let added = "whitespace-added&#10;scope: src/main.rs:1&#10;start: 4&#10;text: &quot; &quot;";
    let removed = "whitespace-removed&#10;scope: src/main.rs:2&#10;start: 0&#10;count: 4";
    assert!(page.contains(&format!(
        "<td class=\"line-number\"><pre>1</pre></td>\n          <td><pre>let value = 1;</pre></td>\n          <td class=\"line-number\"><pre>1</pre></td>\n          <td><pre>let <span class=\"whitespace-added\" title=\"{added}\"> </span>value = 1;</pre></td>"
    )), "{page}");
    assert!(page.contains(&format!(
        "<td class=\"line-number\"><pre>2</pre></td>\n          <td><pre><span class=\"whitespace-removed\" title=\"{removed}\">    </span>let value = 1;</pre></td>\n          <td class=\"line-number\"><pre>2</pre></td>\n          <td><pre>let value = 1;</pre></td>"
    )), "{page}");

    let _ = fs::remove_dir_all(root);
}

#[test]
fn shows_an_import_move_on_the_import_line() {
    let root = std::env::temp_dir().join(format!("semdiff-html-import-{}", std::process::id()));
    let original = root.join("old");
    fs::create_dir_all(original.join("src")).unwrap();
    fs::write(
        original.join("src/main.rs"),
        "use old::path::Item;\nlet item = old::path::Item;\n",
    )
    .unwrap();
    fs::write(original.join("src/report.rs"), "use old::path::Item;\n").unwrap();
    let semdif = root.join("out.yml");
    let html = root.join("out.html");
    fs::write(
        &semdif,
        "\
header:
  semdiff: \"0.1.0\"
  timestamp: \"2020-01-01T00:00:00Z\"
  hash: \"sha256\"
  text-encoding: \"utf-8\"
  binary-encoding: \"base64\"
changes:
  - type: import-moved
    scope: \"src/main.rs:1\"
    details:
      new: 1
      oldPath: \"old::path::Item\"
      newPath: \"new::place::Item\"
",
    )
    .unwrap();

    let with_original = run(&[
        "html",
        original.to_str().unwrap(),
        semdif.to_str().unwrap(),
        html.to_str().unwrap(),
    ]);
    let stderr = String::from_utf8(with_original.stderr).expect("stderr was not utf-8");
    assert!(with_original.status.success(), "{stderr}");
    let page = fs::read_to_string(&html).unwrap();
    let marked = "span-changed\" title=\"import-moved&#10;scope: src/main.rs:1";
    assert!(
        page.contains(&format!(
            "<td class=\"line-number\"><pre>1</pre></td>\n          <td><pre>use <span class=\"{marked}\">old::path::Item</span>;</pre></td>\n          <td class=\"line-number\"><pre>1</pre></td>\n          <td><pre>use <span class=\"{marked}\">new::place::Item</span>;</pre></td>"
        )),
        "{page}"
    );
    assert!(
        !page.contains("let item = <span class=\"span-changed\""),
        "{page}"
    );

    let piece_only = run(&["html", semdif.to_str().unwrap(), html.to_str().unwrap()]);
    let stderr = String::from_utf8(piece_only.stderr).expect("stderr was not utf-8");
    assert!(piece_only.status.success(), "{stderr}");
    let page = fs::read_to_string(&html).unwrap();
    assert!(
        page.contains("<td class=\"span-changed\" title=\"import-moved&#10;scope: src/main.rs:1\"><pre>old::path::Item</pre></td>"),
        "{page}"
    );
    assert!(
        page.contains("<td class=\"span-changed\" title=\"import-moved&#10;scope: src/main.rs:1\"><pre>new::place::Item</pre></td>"),
        "{page}"
    );

    fs::write(
        &semdif,
        "\
header:
  semdiff: \"0.1.0\"
  timestamp: \"2020-01-01T00:00:00Z\"
  hash: \"sha256\"
  text-encoding: \"utf-8\"
  binary-encoding: \"base64\"
changes:
  - type: import-moved
    scope: \"src\"
    details:
      oldPath: \"old::path::Item\"
      newPath: \"new::place::Item\"
",
    )
    .unwrap();
    let directory = run(&[
        "html",
        original.to_str().unwrap(),
        semdif.to_str().unwrap(),
        html.to_str().unwrap(),
    ]);
    let stderr = String::from_utf8(directory.stderr).expect("stderr was not utf-8");
    assert!(directory.status.success(), "{stderr}");
    let page = fs::read_to_string(&html).unwrap();
    let marked = "span-changed\" title=\"import-moved&#10;scope: src";
    assert!(
        page.contains(&format!(
            "<pre>use <span class=\"{marked}\">old::path::Item</span>;</pre>"
        )),
        "{page}"
    );
    assert!(
        page.contains(&format!(
            "<pre>use <span class=\"{marked}\">new::place::Item</span>;</pre>"
        )),
        "{page}"
    );
    assert!(!page.contains("let item = <span"), "{page}");

    let _ = fs::remove_dir_all(root);
}
