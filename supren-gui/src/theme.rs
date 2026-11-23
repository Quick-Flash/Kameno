/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Colours and the app-wide style sheet.

use zgui_ui_tokens::prelude::*;

/// The component library's tokens, set to this app's palette.
pub fn components() -> Theme {
    Theme::dark().with_css(
        "--zui-color-background: #0d0f12;
         --zui-color-foreground: #e7eaf0;
         --zui-color-card: #14171c;
         --zui-color-card-foreground: #e7eaf0;
         --zui-color-popover: #15181e;
         --zui-color-popover-foreground: #e7eaf0;
         --zui-color-primary: #2f6fd6;
         --zui-color-primary-foreground: #ffffff;
         --zui-color-secondary: #1b1f26;
         --zui-color-secondary-foreground: #e7eaf0;
         --zui-color-muted: #1b1f26;
         --zui-color-muted-foreground: #9aa3b2;
         --zui-color-accent: #1c2533;
         --zui-color-accent-foreground: #e7eaf0;
         --zui-color-border: #262b34;
         --zui-color-input: #2a303a;
         --zui-color-ring: #6aa8ff;
         --zui-color-chart-1: #6aa8ff;
         --zui-color-chart-2: #f2a541;
         --zui-radius-base: 8px;",
    )
}

/// Layout and colours for everything the app draws itself.
pub const SHEET: &str = zgui::css!(
    ":root {
        --bg: #0d0f12;
        --side: #111419;
        --card: #14171c;
        --raised: #1b1f26;
        --hover: #1a1e25;
        --active: #1c2533;
        --border: #232831;
        --line: #1d2128;
        --text: #e7eaf0;
        --muted: #9aa3b2;
        --dim: #8a93a3;
        --blue: #6aa8ff;
        --amber: #f2a541;
        --green: #3fd69a;
        --red: #ff7a7a;
        --mono: 'JetBrains Mono', 'DejaVu Sans Mono', monospace;
        background-color: var(--bg);
        color: var(--text);
        font-family: 'Inter', 'Noto Sans', sans-serif;
        font-size: 14px;
    }

    .app { flex-direction: row; width: 100%; height: 100%; }

    .side {
        flex: 0 0 232px;
        background-color: var(--side);
        border-right: 1px solid var(--border);
        padding: 18px 12px;
        gap: 2px;
    }
    .brand { align-items: center; gap: 10px; padding: 4px 10px 18px; font-weight: 700; font-size: 16px; }
    .brand__mark { width: 22px; height: 22px; color: var(--blue); }

    .nav {
        display: flex;
        flex-direction: row;
        align-items: center;
        gap: 10px;
        padding: 10px;
        border-radius: 8px;
        color: #a3abb9;
        font-weight: 500;
    }
    .nav:hover { background-color: var(--hover); color: var(--text); }
    .nav-on { background-color: var(--active); color: var(--text); }
    .nav__icon { width: 18px; height: 18px; }
    .kbd {
        font-family: var(--mono);
        font-size: 11px;
        color: var(--dim);
        border: 1px solid #2a303a;
        border-radius: 4px;
        padding: 1px 5px;
    }

    .dev {
        margin-top: auto;
        background-color: #161a20;
        border: 1px solid var(--border);
        border-radius: 12px;
        padding: 14px;
        gap: 6px;
    }
    .dev__state { align-items: center; gap: 8px; font-weight: 600; }
    .dev__detail { font-size: 12px; color: var(--muted); }
    .dev__port { font-family: var(--mono); font-size: 12px; color: var(--muted); }
    .dev__actions { gap: 6px; margin-top: 6px; }
    .dev__actions > * { flex: 1 1 0; }

    .dot { width: 8px; height: 8px; border-radius: 4px; background-color: #4a515c; }
    .dot-green { background-color: var(--green); }
    .dot-amber { background-color: var(--amber); }
    .dot-red { background-color: var(--red); }
    .dot-blue { background-color: var(--blue); }

    .main { flex: 1 1 0; min-width: 0; position: relative; }
    .drop-overlay {
        display: none;
        position: absolute;
        top: 0;
        right: 0;
        bottom: 0;
        left: 0;
        padding: 12px;
        background-color: rgba(13, 15, 18, 0.9);
    }
    .app:state(drag-over) .drop-overlay { display: flex; }
    .drop-overlay__box {
        flex: 1 1 0;
        align-items: center;
        justify-content: center;
        gap: 10px;
        border: 2px dashed var(--blue);
        border-radius: 16px;
    }
    .drop-overlay__icon { width: 44px; height: 44px; color: var(--blue); }
    .drop-overlay__title { font-size: 20px; font-weight: 600; }
    .top {
        align-items: center;
        gap: 12px;
        padding: 16px 28px;
        border-bottom: 1px solid var(--border);
    }
    .top__title { font-size: 20px; font-weight: 600; }
    .search {
        display: flex;
        flex-direction: row;
        align-items: center;
        gap: 8px;
        background-color: var(--card);
        border: 1px solid #262b34;
        border-radius: 8px;
        padding: 8px 12px;
        color: var(--dim);
        width: 260px;
    }
    .search:hover { border-color: #33405a; color: var(--muted); }
    .search__icon { width: 16px; height: 16px; }

    .page { flex: 1 1 0; min-height: 0; }
    .content { padding: 24px 28px; gap: 20px; }

    .pill {
        align-items: center;
        gap: 6px;
        font-size: 12px;
        font-weight: 600;
        border-radius: 999px;
        padding: 3px 10px;
    }
    .pill-green { background-color: #13291f; color: var(--green); }
    .pill-amber { background-color: #2a2112; color: var(--amber); }
    .pill-red { background-color: #2a1618; color: var(--red); }
    .pill-muted { background-color: var(--raised); color: var(--muted); }
    .pill-blue { background-color: var(--active); color: #9cc4ff; }

    .card {
        background-color: var(--card);
        border: 1px solid var(--border);
        border-radius: 12px;
        padding: 18px;
        min-width: 0;
        gap: 12px;
    }
    .card__head { align-items: center; gap: 16px; }
    .caption {
        font-size: 12px;
        color: var(--dim);
        font-weight: 600;
        letter-spacing: 0.6px;
    }
    .mono { font-family: var(--mono); }
    .muted { color: var(--muted); }
    .small { font-size: 12px; }

    .grid4 { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 16px; }
    .grid3 { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 16px; }
    .span2 { grid-column: span 2; }

    .stat { gap: 8px; }
    .stat__value { font-family: var(--mono); font-size: 26px; font-weight: 500; }

    .legend { align-items: center; gap: 6px; font-size: 12px; color: var(--muted); }
    .legend__swatch { width: 14px; height: 3px; border-radius: 2px; }
    .chart-box { gap: 8px; height: 220px; }
    .chart-axis {
        justify-content: space-between;
        padding: 1px 0;
        width: 36px;
        font-family: var(--mono);
        font-size: 11px;
        color: var(--dim);
        text-align: right;
    }
    .chart { flex: 1 1 0; height: 220px; }

    .bar { height: 6px; border-radius: 3px; background-color: var(--border); }
    .bar__fill { height: 6px; border-radius: 3px; background-color: var(--blue); }
    .mem { gap: 6px; }
    .mem__head { justify-content: space-between; font-size: 13px; }

    .table { gap: 0; }
    .tr {
        align-items: center;
        gap: 12px;
        padding: 9px 10px;
        border-bottom: 1px solid var(--line);
    }
    .tr-head { font-size: 12px; color: var(--dim); font-weight: 600; border-bottom: 1px solid var(--border); }
    .td-name { flex: 0 0 150px; font-family: var(--mono); }
    .td-core { flex: 0 0 40px; color: var(--muted); }
    .td-load { flex: 1 1 0; align-items: center; gap: 10px; }
    .td-num { flex: 0 0 76px; text-align: right; font-family: var(--mono); color: var(--muted); }

    .logline { font-family: var(--mono); font-size: 12px; gap: 6px; }
    .lvl-trace { color: var(--dim); }
    .lvl-debug { color: var(--muted); }
    .lvl-info { color: var(--blue); }
    .lvl-warn { color: var(--amber); }
    .lvl-error { color: var(--red); }

    .toolbar {
        align-items: center;
        gap: 8px;
        padding: 14px 28px;
        border-bottom: 1px solid var(--line);
        flex-wrap: wrap;
    }
    .chip {
        display: flex;
        flex-direction: row;
        align-items: center;
        gap: 6px;
        border: 1px solid #2a303a;
        background-color: var(--card);
        color: #a3abb9;
        border-radius: 999px;
        padding: 6px 12px;
        font-size: 13px;
        font-weight: 500;
    }
    .chip:hover { border-color: #33405a; }
    .chip-on { background-color: var(--active); color: var(--text); border-color: #33405a; }
    .chip__count { font-family: var(--mono); font-size: 12px; color: var(--dim); }
    .btn-on { background-color: var(--active); border-color: #33405a; }

    .log-body { flex: 1 1 0; min-height: 0; padding: 12px 28px; gap: 10px; }
    .log-card { flex: 1 1 0; min-height: 0; padding: 8px 0; position: relative; }
    .log-list { flex: 1 1 0; min-height: 0; }
    .log-row {
        align-items: center;
        gap: 12px;
        padding: 0 16px;
        height: 22px;
        font-family: var(--mono);
        font-size: 12.5px;
        white-space: nowrap;
    }
    .log-row:hover { background-color: #171b21; }
    .log-time { width: 96px; color: var(--dim); }
    .log-module { width: 170px; color: var(--muted); overflow: hidden; text-overflow: ellipsis; }
    .log-msg { flex: 1 1 0; min-width: 0; color: #d6dbe4; overflow: hidden; text-overflow: ellipsis; }
    .log-foot { align-items: center; gap: 16px; font-size: 12px; color: var(--muted); }

    .card__title { font-size: 15px; font-weight: 600; }
    .field { gap: 6px; }
    .seg {
        background-color: #0f1216;
        border: 1px solid #2a303a;
        border-radius: 8px;
        padding: 3px;
        gap: 2px;
    }
    .seg__item {
        flex: 1 1 0;
        white-space: nowrap;
        text-align: center;
        color: #a3abb9;
        font-weight: 500;
        padding: 6px 12px;
        border-radius: 6px;
    }
    .seg__item:hover { color: var(--text); }
    .seg-on { background-color: #232b38; color: var(--text); }
    .seg-auto .seg__item { flex: 0 0 auto; }
    .switch-row { align-items: center; gap: 10px; font-weight: 500; }

    .build { align-items: flex-start; gap: 20px; }
    .build__side { flex: 0 0 320px; gap: 16px; }
    .build__main { flex: 1 1 0; min-width: 0; gap: 16px; }
    .list-card { padding: 8px; gap: 0; }
    .list-card__label { padding: 10px 10px 6px; }
    .list-row {
        display: flex;
        flex-direction: row;
        align-items: center;
        gap: 10px;
        padding: 9px 10px;
        border-radius: 8px;
    }
    .list-row:hover { background-color: var(--hover); }
    .list-row-on { background-color: var(--active); }

    .job { gap: 16px; }
    .stages { align-items: center; gap: 10px; flex-wrap: wrap; }
    .stage { align-items: center; gap: 8px; font-size: 13px; font-weight: 500; color: var(--muted); }
    .stage__mark {
        width: 22px;
        height: 22px;
        border-radius: 11px;
        background-color: var(--raised);
        display: flex;
        align-items: center;
        justify-content: center;
        font-size: 12px;
    }
    .stage-done { color: var(--text); }
    .stage-done .stage__mark { background-color: #13291f; color: var(--green); }
    .stage-active { color: var(--amber); }
    .stage-active .stage__mark { background-color: #2a2112; color: var(--amber); }
    .stage-failed { color: var(--red); }
    .stage-failed .stage__mark { background-color: #2a1618; color: var(--red); }

    .output { padding: 0; gap: 0; }
    .output__bar {
        align-items: center;
        gap: 8px;
        padding: 10px 12px;
        border-bottom: 1px solid var(--border);
    }
    .term {
        height: 460px;
        color: #d6dbe4;
        --terminal-background: #14171c;
        --terminal-foreground: #d6dbe4;
        --terminal-cursor: #6aa8ff;
        --terminal-selection: #2a3a55;
        --terminal-red: #ff7a7a;
        --terminal-bright-red: #ff9a9a;
        --terminal-green: #3fd69a;
        --terminal-bright-green: #6ee7b7;
        --terminal-yellow: #f2a541;
        --terminal-bright-yellow: #fbbf24;
        --terminal-blue: #6aa8ff;
        --terminal-bright-blue: #9cc4ff;
        --terminal-black: #1b1f26;
        --terminal-bright-black: #8a93a3;
    }
    .diagnostics { gap: 6px; padding: 12px 16px; height: 460px; overflow: auto; }
    .diag { font-family: var(--mono); font-size: 12.5px; }

    .settings { align-items: flex-start; gap: 24px; padding-bottom: 32px; }
    .settings__side { flex: 0 0 240px; gap: 8px; }
    .settings__groups { gap: 2px; padding-top: 8px; }
    .settings__main { flex: 1 1 0; min-width: 0; gap: 20px; }
    .group { padding: 0; gap: 0; }
    .group__head { align-items: center; padding: 16px 18px; border-bottom: 1px solid var(--border); }
    .setting {
        align-items: center;
        gap: 24px;
        padding: 14px 18px;
        border-bottom: 1px solid var(--line);
    }
    .setting-dirty { background-color: #171c26; border-left: 3px solid var(--blue); padding-left: 15px; }
    .setting__name { flex: 1 1 260px; min-width: 0; gap: 3px; }
    .setting__control { flex: 0 1 380px; align-items: center; gap: 12px; justify-content: flex-end; }
    .setting__value { width: 48px; text-align: right; }
    .calibration { flex-direction: row; align-items: center; gap: 16px; flex-wrap: wrap; }
    .savebar {
        align-items: center;
        gap: 12px;
        padding: 14px 28px;
        background-color: var(--side);
        border-top: 1px solid var(--border);
    }

    .files { align-items: flex-start; gap: 20px; }
    .files__main { flex: 1 1 0; min-width: 0; gap: 14px; }
    .files__bar { align-items: center; gap: 8px; }
    .files__table { padding: 0; gap: 0; }
    .crumbs { align-items: center; gap: 2px; }
    .crumb { color: #a3abb9; font-weight: 500; padding: 4px 6px; border-radius: 6px; }
    .crumb:hover { background-color: var(--hover); color: var(--text); }
    .crumb-on { color: var(--text); font-weight: 600; }
    .file-row { padding: 6px 14px; min-height: 30px; }
    .file-head { padding: 9px 14px; }
    .file-row:hover { background-color: #171b21; }
    .file-icon { width: 18px; height: 18px; color: var(--muted); }
    .file-icon-dir { color: var(--blue); }
    .file-name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
    .btn-icon { width: 16px; height: 16px; }
    .dropzone {
        align-items: center;
        gap: 14px;
        padding: 22px;
        border: 1.5px dashed #2f3642;
        border-radius: 12px;
        color: var(--muted);
    }
    .app:state(drag-over) .dropzone { border-color: var(--blue); background-color: #141c2a; }
    .dropzone__icon { width: 28px; height: 28px; color: var(--blue); }
    .transfers { flex: 0 0 320px; gap: 14px; }
    .transfer { gap: 4px; }
    .transfers__drive { gap: 8px; padding-top: 14px; border-top: 1px solid var(--border); }

    .empty { gap: 8px; padding: 48px; align-items: center; color: var(--muted); }
    .empty__title { font-size: 16px; font-weight: 600; color: var(--text); }
    "
);
