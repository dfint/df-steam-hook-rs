# Potential Functions for Hooking (Multiline Text and UI)

Notes from analyzing `df_53_15`–`df_53_18` (Windows PE and Linux ELF) and testing on `df_53_18_linux`.

## 1. `curses_text_boxst::add_paragraph`

- **Signature:** `(void *this, const std::string &src, int32_t para_width)`
- **ELF:** exported symbol `_ZN17curses_text_boxst13add_paragraphERKNSt7__cxx1112basic_stringIcSt11char_traitsIcESaIcEEEi` in `libg_src_lib.so` (`0xb7dd0` in `53.18_linux`). Has 1705 call sites in `dwarfort`; inside `libg_src_lib.so`, appending the string to the vector is inlined.
- **PE (RVA):** `0x8e2c40` (`53.15`), `0x8e4b80` (`53.16`), `0x8fe410` (`53.17`), `0x900d70` (`53.18`).
- **Captured:**
  - workshop descriptions during loading (e.g., `"Use tallow (rendered fat) or oil here with lye to make soap."`, `"A useful workshop for pressing liquids from various sources..."` — `add_paragraph hit`).
- **Not captured:**
  - toolbar button tooltips (`"Set tree chopping orders."`, `"Set plant gathering orders."`) did not hit the hooked `add_paragraph` during the session (despite a call site in `dwarfort` at `0x165af8f`);
  - character tab contents (`Traits` / `Values` / `Preferences` / `Needs`).

## 2. `word_wrap` (internal tag-parsing and line-wrapping function)

- **Signature:** `(void *this, const std::string &src)`
- **ELF:** internal `dwarfort` function (not exported), 185 call sites; uses `grab_token_string_pos@plt` internally. Found by `.text` signature scan: `0x1d26ff0` (`53.17`), `0x1d31270` (`53.18`).
- **PE (RVA):** `0xd48820` (`53.15`), `0xd4eef0` (`53.16`), `0xd669c0` (`53.17`), `0xd69e40` (`53.18`).
- **Captured:**
  - full paragraphs with markup tags (`[C:...]`, `[B]`) before line wrapping: the welcome modal (`"Prepare to guide your stout..."`) and the stocks/items screen (`"Here you can see every [C:6:0:1]Item[C:7:0:0]..."`).
- **Limitations / not captured:**
  - because `word_wrap` receives an already concatenated multi-sentence paragraph (with some sentences already translated via `std::string::append`), full-string lookup in `dictionary.csv` misses (`word_wrap miss`). Useful for post-processing/partial translation via Lua;
  - `Traits` / `Values` / `Preferences` / `Needs` tabs do not pass through this function.

## 3. `stringvectst::add_string`

- **Signature:** `(void *this, const std::string &src)`
- **ELF:** internal `dwarfort` function (not exported), 657 call sites. Found by `.text` signature scan: `0x6a2580` (`53.17`), `0x6a2cc0` (`53.18`).
- **PE (RVA):** `0xbb080` (`53.15`), `0xbb700` (`53.16`), `0xbcd30` (`53.17`), `0xbccb0` (`53.18`).
- **Captured:**
  - full paragraphs from the `Traits` tab before line wrapping (e.g., `"[P][C:7:0:1]She does everything in her power to avoid excitement and stress..."`) when added to `stringvectst` right after personality description generation.
- **Limitations / not captured:**
  - `stringvectst::add_string` is used across the entire engine for technical strings and tokens (mod tags like `"dfhack"`, `"qol"`, `"ui"`, `"labor"`, `"creature"`, `"building"`, `"entity"`, `"item"`, etc.), so direct `dictionary.csv` translation inside it is unsafe;
  - safe usage via Lua requires filtering (e.g., checking for `[P]` / `[C:` markup tags or multi-word sentences), or finding a narrower UI-only render/wrap hook;
  - calls from `curses_text_boxst::add_paragraph` inside `libg_src_lib.so` do not go through it because vector insertion is inlined there.

## 4. `separate_string` (tested earlier, reverted)

- **Symbol (ELF):** `_Z15separate_stringRKNSt7__cxx1112basic_stringIcSt11char_traitsIcESaIcEEERSt6vectorIS4_SaIS4_EEi` in `libg_src_lib.so`.
- **Result:** testing with hit/miss logging on the welcome modal, creature descriptions, and button tooltips produced `0` calls (`hit`/`miss`).

## 5. `widgets::text_multiline::set_text` (not tested in-game)

- **Symbol (ELF):** `_ZN7widgets14text_multiline8set_textERKNSt7__cxx1112basic_stringIcSt11char_traitsIcESaIcEEE` (`0x2094f40` in `dwarfort`, `0x131c50` in `libg_src_lib.so` for `53.18`).
- **Result:** `0` direct calls to `0x2094f40` were found in `dwarfort` (`53.18_linux`); the `Traits` tab populates `stringvectst` via `add_string` rather than `text_multiline::set_text`.
