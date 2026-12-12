#!/usr/bin/env python3
"""Merge a cargo llvm-cov HTML report into the three coverage pages.

coverage-source/ keeps the per-file pages. coverage-annotated.html is those
pages in one file, so it opens without the other files beside it.
coverage.html is the totals for src/.
"""

import re
import shutil
import sys
from pathlib import Path

# Room around each file, and a link back to the index.
EXTRA_CSS = (
    "\n\nsection.file { margin: 2.5rem 0 3rem; }\n"
    ".back { margin: 0.75rem 0; }\n"
    ".back a { font-family: -apple-system, sans-serif; }\n\n"
)

# The per-file controls, limited to the file section that contains them.
CONTROL = (
    "<p class='back'><a href='#index'>Index</a></p>"
    "<span class='control'>"
    "<a href='#index' onclick=\"next_line(false, this.closest('section')); return false;\">next uncovered line (L)</a>, "
    "<a href='#index' onclick=\"next_region(false, this.closest('section')); return false;\">next uncovered region (R)</a>, "
    "<a href='#index' onclick=\"next_branch(false, this.closest('section')); return false;\">next uncovered branch (B)</a>"
    "</span>"
)

FILE_CONTROL = re.compile(
    r"<span class='control'><a href='javascript:next_line\(\)'>next uncovered line \(L\)</a>, "
    r"<a href='javascript:next_region\(\)'>next uncovered region \(R\)</a>, "
    r"<a href='javascript:next_branch\(\)'>next uncovered branch \(B\)</a></span>"
)

LINE_ANCHOR = re.compile(r"<a name='L(\d+)' href='#L(\d+)'>")
INDEX_ROW = re.compile(r"<tr class='light-row'>.*?</tr>")

# Walks uncovered lines, regions, and branches inside one file section.
PAGE_SCRIPT = """

function next_uncovered(selector, reverse, scroll_selector, root) {
  const scope = root || document;
  function visit_element(element) {
    element.classList.add("seen");
    element.classList.add("selected");
    if (!scroll_selector) {
      scroll_selector = "tr:has(.selected) td.line-number";
    }
    const scroll_to = scope.querySelector(scroll_selector);
    if (scroll_to) {
      scroll_to.scrollIntoView({behavior: "smooth", block: "center", inline: "end"});
    }
  }
  function select_one() {
    if (!reverse) {
      const previously_selected = scope.querySelector(".selected");
      if (previously_selected) {
        previously_selected.classList.remove("selected");
      }
      return scope.querySelector(selector + ":not(.seen)");
    } else {
      const previously_selected = scope.querySelector(".selected");
      if (previously_selected) {
        previously_selected.classList.remove("selected");
        previously_selected.classList.remove("seen");
      }
      const nodes = scope.querySelectorAll(selector + ".seen");
      if (nodes && nodes.length) {
        return nodes[nodes.length - 1];
      }
      return undefined;
    }
  }
  function reset_all() {
    if (!reverse) {
      scope.querySelectorAll(selector + ".seen").forEach(e => e.classList.remove("seen"));
    } else {
      scope.querySelectorAll(selector + ":not(.seen)").forEach(e => e.classList.add("seen"));
    }
  }
  const uncovered = select_one();
  if (uncovered) {
    visit_element(uncovered);
  } else {
    reset_all();
    const again = select_one();
    if (again) {
      visit_element(again);
    }
  }
}
function next_line(reverse, root) {
  next_uncovered("td.uncovered-line", reverse, null, root);
}
function next_region(reverse, root) {
  next_uncovered("span.red.region", reverse, null, root);
}
function next_branch(reverse, root) {
  next_uncovered("span.red.branch", reverse, null, root);
}
document.addEventListener("keypress", function(event) {
  const reverse = event.shiftKey;
  const selected = document.querySelector(".selected");
  const root = selected ? selected.closest("section.file") : null;
  if (event.code == "KeyL") next_line(reverse, root);
  if (event.code == "KeyB") next_branch(reverse, root);
  if (event.code == "KeyR") next_region(reverse, root);
});

"""


def file_id(rel: str) -> str:
    """Anchor for one source file. Slashes and dots become underscores."""
    return rel.replace("/", "_").replace(".", "_")


def source_path(href: str) -> str:
    """Crate-relative path recorded by an index link, such as src/apply.rs."""
    path = href[len("coverage/") :]
    if path.endswith(".html"):
        path = path[: -len(".html")]
    marker = path.find("/src/")
    if marker == -1:
        raise SystemExit(f"unexpected coverage path {href}")
    return path[marker + 1 :]


def sort_index(index_html: str) -> str:
    """Order index rows by file anchor, so a file sits with its directory."""
    rows = INDEX_ROW.findall(index_html)
    if not rows:
        raise SystemExit("coverage index has no source rows")
    blob = "".join(rows)
    if blob not in index_html:
        raise SystemExit("coverage index rows are not contiguous")

    def key(row: str) -> str:
        href = re.search(r"href='(coverage/[^']+\.html)'", row).group(1)
        return file_id(source_path(href))

    return index_html.replace(blob, "".join(sorted(rows, key=key)), 1)


def file_section(page: str, fid: str) -> str:
    """One source file, with anchors that do not collide with the other files."""
    body = re.search(r"<body>(.*)</body>", page, re.S).group(1)
    body = re.sub(r"^<h2>Coverage Report</h2><h4>Created: [^<]*</h4>", "", body)
    body, replaced = FILE_CONTROL.subn(CONTROL, body, count=1)
    if replaced != 1:
        raise SystemExit(f"missing coverage controls in {fid}")
    body, titled = re.subn(
        r"(<div class='source-name-title'><pre>)/.*?/(?=src/)",
        r"\1",
        body,
        count=1,
    )
    if titled != 1:
        raise SystemExit(f"missing source title in {fid}")

    def anchor(match: re.Match, fid: str = fid) -> str:
        line, href_line = match.group(1), match.group(2)
        if line != href_line:
            raise SystemExit(f"line anchor mismatch in {fid}")
        return f"<a id='{fid}-L{line}' name='{fid}-L{line}' href='#{fid}-L{line}'>"

    body = LINE_ANCHOR.sub(anchor, body)
    if re.search(r"href='#L\d+'", body) or re.search(r"name='L\d+'", body):
        raise SystemExit(f"unscoped line anchor in {fid}")
    return f"<section class='file' id='{fid}'>{body}</section>"


def totals_page(index_html: str, commit: str, label: str) -> str:
    """The line, function, and region totals, with branches when llvm-cov has them."""
    row = re.search(r"<tr class='light-row-bold'>(.*?)</tr>", index_html).group(1)
    cells = re.findall(r"<pre>\s*([^<]*)</pre>", row)
    parsed = []
    for cell in cells[1:]:
        text = cell.strip()
        if text.startswith("-"):
            parsed.append((0, 0, None))
            continue
        match = re.fullmatch(r"([0-9.]+)% \(([0-9]+)/([0-9]+)\)", text)
        if not match:
            raise SystemExit(f"unparsed total {text!r}")
        parsed.append((int(match.group(2)), int(match.group(3)), match.group(1)))
    # llvm-cov lists function, line, region, branch. The page lists lines first.
    order = [parsed[1], parsed[0], parsed[2], parsed[3]]
    labels = ["Lines", "Functions", "Regions", "Branches"]
    body = []
    for name, (covered, total, percent) in zip(labels, order):
        shown = "—" if percent is None else f"{percent}%"
        body.append(
            f"<tr><td>{name}</td><td>{covered}</td><td>{total}</td>"
            f"<td>{total - covered}</td><td>{shown}</td></tr>"
        )
    rows = "\n".join(body)
    return f"""<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>semdiff coverage</title>
</head>
<body>
<h1>semdiff coverage</h1>
<p>{label} at {commit}. <code>cargo test</code> with <code>-C instrument-coverage</code>. llvm-cov totals for <code>src/</code>. Dependencies are omitted.</p>
<table>
<thead>
<tr><th>Metric</th><th>Covered</th><th>Total</th><th>Missed</th><th>Cover</th></tr>
</thead>
<tbody>
{rows}
</tbody>
</table>
</body>
</html>
"""


def annotated_page(source: Path, index_html: str, commit: str) -> str:
    """The index and every source file, in one HTML file."""
    index_body = re.search(r"<body>(.*)</body>", index_html, re.S).group(1)
    hrefs = re.findall(r"href='(coverage/[^']+\.html)'", index_body)
    rewritten = index_body
    sections = []
    for href in hrefs:
        fid = file_id(source_path(href))
        rewritten = rewritten.replace(f"href='{href}'", f"href='#{fid}'", 1)
        sections.append(file_section((source / href).read_text(), fid))
    style = (source / "style.css").read_text()
    short = commit[:7]
    return (
        "<!doctype html>\n<html>\n<head>\n"
        '<meta name="viewport" content="width=device-width,initial-scale=1">\n'
        '<meta charset="UTF-8">\n'
        f"<title>semdiff coverage {short}</title>\n"
        "<style>\n"
        f"{style}{EXTRA_CSS}"
        "</style>\n</head>\n<body>\n"
        '<section id="index">\n'
        f"{rewritten}\n"
        "</section>\n"
        + "".join(sections)
        + "\n<script>"
        + PAGE_SCRIPT
        + "</script>\n</body>\n</html>\n"
    )


def main() -> None:
    if len(sys.argv) != 5:
        raise SystemExit(
            "usage: merge_coverage.py LLVM_HTML_DIR OUTPUT_DIR COMMIT LABEL"
        )
    html_dir = Path(sys.argv[1])
    out = Path(sys.argv[2])
    commit = sys.argv[3]
    label = sys.argv[4]
    if not (html_dir / "index.html").is_file():
        raise SystemExit(f"no index.html in {html_dir}")

    source = out / "coverage-source"
    if source.exists():
        shutil.rmtree(source)
    shutil.copytree(html_dir, source)
    index_html = sort_index((source / "index.html").read_text())
    (source / "index.html").write_text(index_html)
    (out / "coverage-annotated.html").write_text(annotated_page(source, index_html, commit))
    (out / "coverage.html").write_text(totals_page(index_html, commit, label))


if __name__ == "__main__":
    main()
