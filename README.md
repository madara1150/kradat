<div align="center">

<img src="app/icon-192.png" width="96" alt="Kradat icon">

# Kradat · กระดาษ

**A Thai-first office app for Windows. Word, Excel and PDF in one window.**

[![Release](https://img.shields.io/github/v/release/madara1150/kradat?label=release&color=2b4c9b)](https://github.com/madara1150/kradat/releases/latest)
[![Windows 10 and 11](https://img.shields.io/badge/Windows-10%20%7C%2011-2b4c9b)](#install)
[![License: PolyForm Noncommercial](https://img.shields.io/badge/license-noncommercial-1e7a4f)](LICENSE.md)

[**Download for Windows**](https://github.com/madara1150/kradat/releases/latest/download/KradatSetup.exe) · [All releases](https://github.com/madara1150/kradat/releases) · [ภาษาไทย](README.th.md)

</div>

![A Thai report open in the document editor](docs/images/document.png)

Kradat (กระดาษ, "paper") opens and edits `.docx`, `.xlsx`, `.csv` and `.pdf` files. Page layout, spreadsheet calculation and PDF editing are written in Rust and run as WebAssembly. Your files are processed on your own computer and are never uploaded.

The app's own menus are in Thai.

## Highlights

- **Built around Thai.** Line breaks between words, correct vowel and tone mark placement, Thai digits, Buddhist-era dates, `BAHTTEXT`, and a fix for text typed in the wrong keyboard layout.
- **Three editors, one window.** Documents, sheets and PDFs open as tabs side by side.
- **Real PDF text editing.** Click a line and retype it. The old text is removed from the file, not covered up.
- **Find any command.** Press <kbd>Ctrl</kbd>+<kbd>K</kbd> and type what you want to do.
- **Light and dark themes** that follow Windows.
- **Updates from inside the app.** When a new version is out, an update button appears. One press downloads and installs it.

| Sheets | PDF |
| --- | --- |
| ![A budget sheet with totals and the amount in Thai words](docs/images/sheet.png) | ![A PDF with a highlight and a signature](docs/images/pdf.png) |
| **Home** | **Dark theme** |
| ![Start page](docs/images/home.png) | ![The document editor in dark theme](docs/images/document-dark.png) |

## Install

1. Download [`KradatSetup.exe`](https://github.com/madara1150/kradat/releases/latest/download/KradatSetup.exe).
2. Open it and press **ติดตั้ง** (Install).

It needs Windows 10 or 11 with Microsoft Edge. It does not need administrator rights or Node.js. To remove it, go to Settings > Apps. Your documents are kept.

From version 1.1.0 on, the installed app asks GitHub every few hours whether there is a new version. It sends nothing about you or your files, and checks the downloaded installer against the checksum GitHub lists before opening it. To turn this off, press <kbd>Ctrl</kbd>+<kbd>K</kbd> and choose **ปิดการเช็กรุ่นใหม่เอง**. Version 1.0.0 has no update button, so download 1.1.0 by hand once.

![The installer: a pen traces the letter ก while files are copied](docs/images/setup.png)

> [!IMPORTANT]
> The installer is not code-signed yet. SmartScreen may warn about an unknown publisher, and computers with **Smart App Control** turned on will block it. Each release includes a SHA-256 checksum, so you can check that your download is intact.

## What it can do

<details open>
<summary><b>Documents (.docx)</b></summary>

- Fonts, paragraphs, styles, multilevel lists, find and replace
- Tables, pictures, shapes, text boxes, WordArt, equations, cover pages
- Headers, footers, page numbers, columns, sections, watermarks, page borders
- Table of contents, footnotes, endnotes, captions, cross-references
- Mail merge from `.xlsx` or `.csv`
- Comments, tracked changes, and comparing two versions
- Export to PDF with embedded fonts

</details>

<details>
<summary><b>Sheets (.xlsx, .csv)</b></summary>

- More than 400 functions, with hints while you type, named ranges, and arrows that show which cells a formula uses
- Charts: column, bar, line, area, pie, doughnut, scatter, radar and combined
- Tables with styles and a totals row, filters, multi-level sorting, subtotals and grouped rows
- Conditional formatting: rules, data bars, color scales and icon sets
- Data validation with drop-down lists, goal seek, text to columns, removing duplicates
- Summary tables made of live formulas, by row and column
- Pictures, notes, links, cell styles, frozen panes, sheet protection
- Page setup: print area, page breaks, repeated titles, headers and footers, fit to page
- Thai dates in the Buddhist era and amounts written out in Thai
- Export to PDF and CSV

</details>

<details>
<summary><b>PDF</b></summary>

- Edit and add text, highlight, underline, draw, add shapes and pictures, sign
- Rotate, delete, reorder, merge and extract pages

</details>

### Known limits

- The older `.doc` and `.xls` formats are not supported.
- Documents: no spell check, charts, SmartArt or picture cropping. One header set is used for the whole document.
- Sheets: no PivotTables (summary tables take their place), macros, slicers, sparklines or shapes. A workbook that has them is saved as a copy only, because those parts would be lost.
- Sheets: formulas that name table columns are saved as plain cell ranges. `AGGREGATE`, `GROUPBY` and `PIVOTBY` do not work.
- PDF: password-protected files are read-only, and form filling is not supported.

## Development

| Path | What it is |
| --- | --- |
| [`core/`](core) | Rust engine: documents, sheets, PDF, Thai word breaking |
| [`app/`](app) | Interface in plain JavaScript, no build step. `app/pkg` is the compiled engine |
| [`win/`](win) | Windows launcher, installer and uninstaller in C# |
| [`test/`](test) | Checks on real files, in real Edge, and of the installer |
| [`docs/`](docs) | Screenshots and release notes |
| [`server.mjs`](server.mjs) | Small local server, on 127.0.0.1 only |

**Run from source** with Node.js 24 and Microsoft Edge:

```sh
npm start
```

**Build the installer.** This uses the C# compiler that comes with Windows and downloads nothing:

```sh
npm run build            # dist/KradatSetup.exe
npm run test:installer   # installs, updates and removes it in Windows Sandbox
npm run test:update      # updates an installed copy from inside the app, also in the sandbox
```

**Change the Rust engine** in WSL (Ubuntu) with Rust, the `wasm32-unknown-unknown` target and `wasm-bindgen-cli` in the version listed in `core/Cargo.lock`:

```sh
wsl bash tools.sh test   # or lint, wasm
```

**Publish a release.** The tag starts a [workflow](.github/workflows/release.yml) that builds the installer and attaches it to the release:

```sh
npm version patch        # or minor, major
git push --follow-tags
```

## License

[PolyForm Noncommercial 1.0.0](LICENSE.md). You may use, study, change and share Kradat, and build on it, for any **noncommercial** purpose. Keep the license and the copyright notice with every copy. Commercial use is not allowed without separate permission; open an [issue](https://github.com/madara1150/kradat/issues) to ask.

This is a source-available license, not an open source one. Bundled fonts and libraries keep their own licenses, listed in [`licenses/`](licenses).
