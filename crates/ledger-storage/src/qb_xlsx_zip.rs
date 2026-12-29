use crate::qb_export::{build_zip_archive, iso_to_qb_date, map_subtype_to_qbo_detail_type};
use crate::qbx::{
    QbImportPreview, StagedQbAccount, StagedQbEntity, StagedQbLine, StagedQbTransaction,
};
use crate::LedgerStorage;
use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use chrono::NaiveDate;
use flate2::{read::DeflateDecoder, Crc};
use ledger_core::{AccountSubtype, AccountType, LedgerError, LedgerResult, Money, ReportEngine};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::io::Read;

// ============================================================================
// Public CSV Mapping Structs
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CsvColumnMapping {
    pub preset_name: String,
    pub has_header: bool,
    pub delimiter: String,
    pub date_col: Option<usize>,
    pub description_col: Option<usize>,
    pub amount_col: Option<usize>,
    pub debit_col: Option<usize>,
    pub credit_col: Option<usize>,
    pub account_col: Option<usize>,
    pub offset_account_col: Option<usize>,
    pub counterparty_col: Option<usize>,
    pub doc_number_col: Option<usize>,
    pub class_col: Option<usize>,
    pub memo_col: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CsvHeaderInspection {
    pub delimiter: String,
    pub headers: Vec<String>,
    pub sample_rows: Vec<Vec<String>>,
    pub suggested_preset: String,
    pub suggested_mapping: CsvColumnMapping,
}

// ============================================================================
// PKZIP Reader (Central Directory / EOCD scan)
// ============================================================================

fn read_u16_le(bytes: &[u8], offset: usize) -> Result<u16, String> {
    let slice = bytes
        .get(offset..offset + 2)
        .ok_or_else(|| format!("Unexpected EOF reading u16 at offset {}", offset))?;
    Ok(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_u32_le(bytes: &[u8], offset: usize) -> Result<u32, String> {
    let slice = bytes
        .get(offset..offset + 4)
        .ok_or_else(|| format!("Unexpected EOF reading u32 at offset {}", offset))?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

/// Reads all file entries from a PKZIP archive via its Central Directory (EOCD scan).
/// Supports Stored (method 0) and Deflate (method 8) compression, including entries
/// written with streaming data descriptors (general-purpose bit 3).
pub fn read_zip_entries(zip_bytes: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    const EOCD_SIG: u32 = 0x0605_4b50;
    const CD_SIG: u32 = 0x0201_4b50;
    const LOCAL_SIG: u32 = 0x0403_4b50;
    const EOCD_MIN_LEN: usize = 22;
    const MAX_COMMENT_LEN: usize = 65_535;

    if zip_bytes.len() < EOCD_MIN_LEN {
        return Err("Archive is too small to be a valid PKZIP file".to_string());
    }

    let search_start = zip_bytes.len().saturating_sub(EOCD_MIN_LEN + MAX_COMMENT_LEN);
    let mut eocd_offset: Option<usize> = None;
    for pos in (search_start..=zip_bytes.len() - EOCD_MIN_LEN).rev() {
        if read_u32_le(zip_bytes, pos)? == EOCD_SIG {
            let comment_len = read_u16_le(zip_bytes, pos + 20)? as usize;
            if pos + EOCD_MIN_LEN + comment_len == zip_bytes.len() {
                eocd_offset = Some(pos);
                break;
            }
            if eocd_offset.is_none() {
                eocd_offset = Some(pos);
            }
        }
    }

    let eocd_pos = eocd_offset
        .ok_or_else(|| "Could not find PKZIP End of Central Directory (EOCD) record".to_string())?;

    let total_entries = read_u16_le(zip_bytes, eocd_pos + 10)? as usize;
    let cd_size = read_u32_le(zip_bytes, eocd_pos + 12)? as usize;
    let cd_offset = read_u32_le(zip_bytes, eocd_pos + 16)? as usize;

    if total_entries == 0xFFFF || cd_size == 0xFFFF_FFFF || cd_offset == 0xFFFF_FFFF {
        return Err("ZIP64 archives are not supported by the built-in reader".to_string());
    }

    let cd_end = cd_offset
        .checked_add(cd_size)
        .ok_or_else(|| "Central Directory offset overflow".to_string())?;
    if cd_end > zip_bytes.len() {
        return Err("Central Directory extends past end of ZIP archive".to_string());
    }

    let mut entries = Vec::with_capacity(total_entries);
    let mut cursor = cd_offset;

    for idx in 0..total_entries {
        if cursor + 46 > zip_bytes.len() {
            return Err(format!("Truncated Central Directory entry at index {}", idx));
        }
        let sig = read_u32_le(zip_bytes, cursor)?;
        if sig != CD_SIG {
            return Err(format!(
                "Invalid Central Directory signature 0x{:08x} at index {}",
                sig, idx
            ));
        }

        let method = read_u16_le(zip_bytes, cursor + 10)?;
        let expected_crc = read_u32_le(zip_bytes, cursor + 16)?;
        let comp_size = read_u32_le(zip_bytes, cursor + 20)? as usize;
        let _uncomp_size = read_u32_le(zip_bytes, cursor + 24)? as usize;
        let name_len = read_u16_le(zip_bytes, cursor + 28)? as usize;
        let extra_len = read_u16_le(zip_bytes, cursor + 30)? as usize;
        let comment_len = read_u16_le(zip_bytes, cursor + 32)? as usize;
        let local_header_offset = read_u32_le(zip_bytes, cursor + 42)? as usize;

        let name_start = cursor + 46;
        let name_end = name_start
            .checked_add(name_len)
            .ok_or_else(|| "Filename length overflow in Central Directory".to_string())?;
        let name_bytes = zip_bytes
            .get(name_start..name_end)
            .ok_or_else(|| format!("Truncated filename in Central Directory entry {}", idx))?;
        let entry_name = String::from_utf8_lossy(name_bytes).replace('\\', "/");

        cursor = name_end
            .checked_add(extra_len)
            .and_then(|v| v.checked_add(comment_len))
            .ok_or_else(|| "Central Directory record overflow".to_string())?;

        // Skip directory placeholder entries
        if entry_name.ends_with('/') {
            continue;
        }

        if local_header_offset + 30 > zip_bytes.len() {
            return Err(format!(
                "Local file header offset out of bounds for '{}'",
                entry_name
            ));
        }
        let local_sig = read_u32_le(zip_bytes, local_header_offset)?;
        if local_sig != LOCAL_SIG {
            return Err(format!(
                "Invalid local file header signature 0x{:08x} for '{}'",
                local_sig, entry_name
            ));
        }
        let local_name_len = read_u16_le(zip_bytes, local_header_offset + 26)? as usize;
        let local_extra_len = read_u16_le(zip_bytes, local_header_offset + 28)? as usize;

        let data_start = local_header_offset
            .checked_add(30)
            .and_then(|v| v.checked_add(local_name_len))
            .and_then(|v| v.checked_add(local_extra_len))
            .ok_or_else(|| format!("Data offset overflow for '{}'", entry_name))?;
        let data_end = data_start
            .checked_add(comp_size)
            .ok_or_else(|| format!("Compressed size overflow for '{}'", entry_name))?;
        let compressed = zip_bytes
            .get(data_start..data_end)
            .ok_or_else(|| format!("Truncated compressed data for '{}'", entry_name))?;

        let payload = match method {
            0 => compressed.to_vec(),
            8 => {
                let mut decoder = DeflateDecoder::new(compressed);
                let mut out = Vec::new();
                decoder.read_to_end(&mut out).map_err(|e| {
                    format!("Deflate decompression failed for '{}': {}", entry_name, e)
                })?;
                out
            }
            other => {
                return Err(format!(
                    "Unsupported ZIP compression method {} for '{}'",
                    other, entry_name
                ));
            }
        };

        if expected_crc != 0 {
            let mut crc = Crc::new();
            crc.update(&payload);
            let actual_crc = crc.sum();
            if actual_crc != expected_crc {
                return Err(format!(
                    "CRC32 mismatch for '{}' (expected 0x{:08x}, got 0x{:08x})",
                    entry_name, expected_crc, actual_crc
                ));
            }
        }

        entries.push((entry_name, payload));
    }

    Ok(entries)
}

// ============================================================================
// XML / OpenXML (.XLSX) Writer & Reader
// ============================================================================

fn escape_xml_text(val: &str) -> String {
    let mut out = String::with_capacity(val.len());
    for ch in val.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            // Strip illegal XML 1.0 control characters
            '\u{00}'..='\u{08}' | '\u{0B}' | '\u{0C}' | '\u{0E}'..='\u{1F}' => {}
            other => out.push(other),
        }
    }
    out
}

fn unescape_xml(val: &str) -> String {
    if !val.contains('&') {
        return val.to_string();
    }
    let mut out = String::with_capacity(val.len());
    let mut rest = val;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after_amp = &rest[amp + 1..];
        if let Some(semi) = after_amp.find(';') {
            let entity = &after_amp[..semi];
            let decoded = match entity {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                    u32::from_str_radix(&entity[2..], 16)
                        .ok()
                        .and_then(char::from_u32)
                }
                _ if entity.starts_with('#') => entity[1..]
                    .parse::<u32>()
                    .ok()
                    .and_then(char::from_u32),
                _ => None,
            };
            if let Some(ch) = decoded {
                out.push(ch);
                rest = &after_amp[semi + 1..];
                continue;
            }
        }
        out.push('&');
        rest = after_amp;
    }
    out.push_str(rest);
    out
}

fn sanitize_sheet_name(raw: &str, used: &mut HashSet<String>) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| match c {
            '\\' | '/' | '?' | '*' | '[' | ']' | ':' => ' ',
            '\u{00}'..='\u{1F}' => ' ',
            other => other,
        })
        .collect::<String>()
        .trim()
        .to_string();
    let base = if cleaned.is_empty() {
        "Sheet".to_string()
    } else {
        cleaned.chars().take(31).collect::<String>()
    };
    let mut candidate = base.clone();
    let mut suffix = 2usize;
    while !used.insert(candidate.to_lowercase()) {
        let tag = format!(" ({})", suffix);
        let max_base = 31usize.saturating_sub(tag.len());
        let prefix: String = base.chars().take(max_base).collect();
        candidate = format!("{}{}", prefix, tag);
        suffix += 1;
    }
    candidate
}

fn col_index_to_letters(mut col: usize) -> String {
    let mut chars = Vec::new();
    loop {
        let rem = (col % 26) as u8;
        chars.push((b'A' + rem) as char);
        if col < 26 {
            break;
        }
        col = col / 26 - 1;
    }
    chars.into_iter().rev().collect()
}

fn col_letters_to_index(cell_ref: &str) -> Option<usize> {
    let mut result = 0usize;
    let mut seen = false;
    for ch in cell_ref.bytes() {
        if ch.is_ascii_alphabetic() {
            let val = (ch.to_ascii_uppercase() - b'A') as usize + 1;
            result = result.checked_mul(26)?.checked_add(val)?;
            seen = true;
        } else {
            break;
        }
    }
    if seen {
        Some(result - 1)
    } else {
        None
    }
}

fn is_xlsx_numeric_literal(s: &str) -> bool {
    if s.is_empty() || s.len() > 15 {
        return false;
    }
    let unsigned = s.strip_prefix('-').unwrap_or(s);
    if unsigned.is_empty() {
        return false;
    }
    let mut dot_seen = false;
    let mut digits = 0usize;
    for ch in unsigned.bytes() {
        if ch.is_ascii_digit() {
            digits += 1;
        } else if ch == b'.' && !dot_seen {
            dot_seen = true;
        } else {
            return false;
        }
    }
    if digits == 0 {
        return false;
    }
    // Preserve leading-zero identifiers like "00123" as text
    if !dot_seen && unsigned.len() > 1 && unsigned.starts_with('0') {
        return false;
    }
    if dot_seen && unsigned.starts_with("00") {
        return false;
    }
    if unsigned.starts_with('.') || unsigned.ends_with('.') {
        return false;
    }
    s.parse::<f64>().map(|v| v.is_finite()).unwrap_or(false)
}

/// Builds a valid OpenXML `.xlsx` workbook archive in memory using `crate::qb_export::build_zip_archive`.
pub fn build_xlsx_workbook(sheets: &[(&str, Vec<Vec<String>>)]) -> Vec<u8> {
    let owned_default;
    let effective_sheets: &[(&str, Vec<Vec<String>>)] = if sheets.is_empty() {
        owned_default = vec![("Sheet1", Vec::new())];
        &owned_default
    } else {
        sheets
    };

    let mut used_names = HashSet::new();
    let sheet_names: Vec<String> = effective_sheets
        .iter()
        .map(|(name, _)| sanitize_sheet_name(name, &mut used_names))
        .collect();

    // [Content_Types].xml
    let mut content_types = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
         <Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\n\
           <Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\n\
           <Default Extension=\"xml\" ContentType=\"application/xml\"/>\n\
           <Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/>\n\
           <Override PartName=\"/xl/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml\"/>\n",
    );
    for i in 1..=effective_sheets.len() {
        content_types.push_str(&format!(
            "  <Override PartName=\"/xl/worksheets/sheet{}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/>\n",
            i
        ));
    }
    content_types.push_str("</Types>");

    // _rels/.rels
    let root_rels = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
         <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\n\
           <Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"xl/workbook.xml\"/>\n\
         </Relationships>",
    );

    // xl/workbook.xml
    let mut workbook_xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
         <workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\">\n\
           <sheets>\n",
    );
    for (idx, name) in sheet_names.iter().enumerate() {
        workbook_xml.push_str(&format!(
            "    <sheet name=\"{}\" sheetId=\"{}\" r:id=\"rId{}\"/>\n",
            escape_xml_text(name),
            idx + 1,
            idx + 1
        ));
    }
    workbook_xml.push_str("  </sheets>\n</workbook>");

    // xl/_rels/workbook.xml.rels
    let mut wb_rels = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
         <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\n",
    );
    for idx in 0..effective_sheets.len() {
        wb_rels.push_str(&format!(
            "  <Relationship Id=\"rId{}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet{}.xml\"/>\n",
            idx + 1,
            idx + 1
        ));
    }
    wb_rels.push_str(&format!(
        "  <Relationship Id=\"rId{}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/>\n",
        effective_sheets.len() + 1
    ));
    wb_rels.push_str("</Relationships>");

    // xl/styles.xml (style 0 = regular, style 1 = bold header)
    let styles_xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
         <styleSheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\">\n\
           <fonts count=\"2\">\n\
             <font><sz val=\"11\"/><name val=\"Calibri\"/></font>\n\
             <font><b/><sz val=\"11\"/><name val=\"Calibri\"/></font>\n\
           </fonts>\n\
           <fills count=\"2\">\n\
             <fill><patternFill patternType=\"none\"/></fill>\n\
             <fill><patternFill patternType=\"gray125\"/></fill>\n\
           </fills>\n\
           <borders count=\"1\"><border><left/><right/><top/><bottom/><diagonal/></border></borders>\n\
           <cellStyleXfs count=\"1\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\"/></cellStyleXfs>\n\
           <cellXfs count=\"2\">\n\
             <xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\"/>\n\
             <xf numFmtId=\"0\" fontId=\"1\" fillId=\"0\" borderId=\"0\" xfId=\"0\" applyFont=\"1\"/>\n\
           </cellXfs>\n\
         </styleSheet>",
    );

    // xl/worksheets/sheetN.xml
    let mut sheet_paths: Vec<String> = Vec::with_capacity(effective_sheets.len());
    let mut sheet_xmls: Vec<String> = Vec::with_capacity(effective_sheets.len());

    for (idx, (_, rows)) in effective_sheets.iter().enumerate() {
        let mut ws = String::from(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
             <worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\">\n\
               <sheetData>\n",
        );
        for (r_idx, row) in rows.iter().enumerate() {
            let row_num = r_idx + 1;
            if row.is_empty() {
                ws.push_str(&format!("    <row r=\"{}\"/>\n", row_num));
                continue;
            }
            ws.push_str(&format!("    <row r=\"{}\">", row_num));
            for (c_idx, val) in row.iter().enumerate() {
                let cell_ref = format!("{}{}", col_index_to_letters(c_idx), row_num);
                let style_attr = if r_idx == 0 { " s=\"1\"" } else { "" };
                if r_idx > 0 && is_xlsx_numeric_literal(val) {
                    ws.push_str(&format!(
                        "<c r=\"{}\"{} t=\"n\"><v>{}</v></c>",
                        cell_ref, style_attr, val
                    ));
                } else {
                    ws.push_str(&format!(
                        "<c r=\"{}\"{} t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>",
                        cell_ref,
                        style_attr,
                        escape_xml_text(val)
                    ));
                }
            }
            ws.push_str("</row>\n");
        }
        ws.push_str("  </sheetData>\n</worksheet>");
        sheet_paths.push(format!("xl/worksheets/sheet{}.xml", idx + 1));
        sheet_xmls.push(ws);
    }

    let mut archive_entries: Vec<(&str, &[u8])> = Vec::with_capacity(5 + effective_sheets.len());
    archive_entries.push(("[Content_Types].xml", content_types.as_bytes()));
    archive_entries.push(("_rels/.rels", root_rels.as_bytes()));
    archive_entries.push(("xl/workbook.xml", workbook_xml.as_bytes()));
    archive_entries.push(("xl/_rels/workbook.xml.rels", wb_rels.as_bytes()));
    archive_entries.push(("xl/styles.xml", styles_xml.as_bytes()));
    for i in 0..effective_sheets.len() {
        archive_entries.push((sheet_paths[i].as_str(), sheet_xmls[i].as_bytes()));
    }

    build_zip_archive(&archive_entries)
}

fn extract_xml_attr(tag: &str, attr_name: &str) -> Option<String> {
    let bytes = tag.as_bytes();
    let needle = attr_name.as_bytes();
    let mut i = 0usize;
    while i + needle.len() < bytes.len() {
        if &bytes[i..i + needle.len()] == needle {
            let prev_ok = i == 0 || matches!(bytes[i - 1], b' ' | b'\t' | b'\r' | b'\n' | b'<');
            let after_name = i + needle.len();
            if prev_ok {
                let mut j = after_name;
                while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                    j += 1;
                }
                if j < bytes.len() && bytes[j] == b'=' {
                    j += 1;
                    while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                        j += 1;
                    }
                    if j < bytes.len() && (bytes[j] == b'"' || bytes[j] == b'\'') {
                        let quote = bytes[j];
                        let val_start = j + 1;
                        if let Some(rel_end) = bytes[val_start..].iter().position(|&b| b == quote) {
                            let raw = &tag[val_start..val_start + rel_end];
                            return Some(unescape_xml(raw));
                        }
                    }
                }
            }
        }
        i += 1;
    }
    None
}

/// Concatenates text inside all `<t>` / `<t ...>` elements within `fragment`,
/// skipping any `<rPh>...</rPh>` phonetic hint blocks.
fn extract_xml_text_runs(fragment: &str) -> String {
    let mut stripped = String::with_capacity(fragment.len());
    let mut rest = fragment;
    while let Some(ph_start) = rest.find("<rPh") {
        stripped.push_str(&rest[..ph_start]);
        if let Some(ph_end) = rest[ph_start..].find("</rPh>") {
            rest = &rest[ph_start + ph_end + "</rPh>".len()..];
        } else {
            break;
        }
    }
    stripped.push_str(rest);

    let mut out = String::new();
    let mut cur = stripped.as_str();
    while let Some(t_pos) = cur.find("<t") {
        let after_lt = &cur[t_pos + 2..];
        let next_ch = after_lt.chars().next();
        if !matches!(next_ch, Some('>') | Some(' ') | Some('\t') | Some('\r') | Some('\n') | Some('/'))
        {
            cur = after_lt;
            continue;
        }
        let Some(tag_close) = after_lt.find('>') else {
            break;
        };
        let header = &after_lt[..tag_close];
        if header.trim_end().ends_with('/') {
            cur = &after_lt[tag_close + 1..];
            continue;
        }
        let inner_start = &after_lt[tag_close + 1..];
        if let Some(end_t) = inner_start.find("</t>") {
            out.push_str(&unescape_xml(&inner_start[..end_t]));
            cur = &inner_start[end_t + "</t>".len()..];
        } else {
            break;
        }
    }
    out
}

fn extract_first_tag_inner(fragment: &str, tag_name: &str) -> Option<String> {
    let open_prefix = format!("<{}", tag_name);
    let close_tag = format!("</{}>", tag_name);
    let mut cur = fragment;
    while let Some(pos) = cur.find(&open_prefix) {
        let after = &cur[pos + open_prefix.len()..];
        let next_ch = after.chars().next();
        if !matches!(next_ch, Some('>') | Some(' ') | Some('\t') | Some('\r') | Some('\n') | Some('/'))
        {
            cur = after;
            continue;
        }
        let tag_close = after.find('>')?;
        if after[..tag_close].trim_end().ends_with('/') {
            return Some(String::new());
        }
        let inner = &after[tag_close + 1..];
        let end_pos = inner.find(&close_tag)?;
        return Some(inner[..end_pos].to_string());
    }
    None
}

fn parse_shared_strings(xml: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = xml;
    while let Some(pos) = cur.find("<si") {
        let after = &cur[pos + 3..];
        let next_ch = after.chars().next();
        if !matches!(next_ch, Some('>') | Some(' ') | Some('\t') | Some('\r') | Some('\n') | Some('/'))
        {
            cur = after;
            continue;
        }
        let Some(tag_close) = after.find('>') else {
            break;
        };
        if after[..tag_close].trim_end().ends_with('/') {
            out.push(String::new());
            cur = &after[tag_close + 1..];
            continue;
        }
        let inner = &after[tag_close + 1..];
        if let Some(end_pos) = inner.find("</si>") {
            out.push(extract_xml_text_runs(&inner[..end_pos]));
            cur = &inner[end_pos + "</si>".len()..];
        } else {
            break;
        }
    }
    out
}

fn normalize_openxml_target(target: &str) -> String {
    let cleaned = target.replace('\\', "/");
    if let Some(stripped) = cleaned.strip_prefix('/') {
        stripped.to_lowercase()
    } else if cleaned.to_lowercase().starts_with("xl/") {
        cleaned.to_lowercase()
    } else {
        format!("xl/{}", cleaned.trim_start_matches("./")).to_lowercase()
    }
}

fn parse_workbook_rels(xml: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let mut cur = xml;
    while let Some(pos) = cur.find("<Relationship") {
        let after = &cur[pos..];
        let Some(tag_end) = after.find('>') else {
            break;
        };
        let tag = &after[..tag_end + 1];
        if let (Some(id), Some(target)) = (extract_xml_attr(tag, "Id"), extract_xml_attr(tag, "Target")) {
            map.insert(id, normalize_openxml_target(&target));
        }
        cur = &after[tag_end + 1..];
    }
    map
}

fn parse_workbook_sheets_meta(xml: &str) -> Vec<(String, Option<String>)> {
    let mut out = Vec::new();
    let mut cur = xml;
    while let Some(pos) = cur.find("<sheet") {
        let after = &cur[pos + 6..];
        let next_ch = after.chars().next();
        if !matches!(next_ch, Some(' ') | Some('\t') | Some('\r') | Some('\n') | Some('>') | Some('/'))
        {
            cur = after;
            continue;
        }
        let Some(tag_end) = after.find('>') else {
            break;
        };
        let tag = &cur[pos..pos + 6 + tag_end + 1];
        if let Some(name) = extract_xml_attr(tag, "name") {
            let rid = extract_xml_attr(tag, "r:id").or_else(|| extract_xml_attr(tag, "id"));
            out.push((name, rid));
        }
        cur = &after[tag_end + 1..];
    }
    out
}

fn parse_worksheet_rows(xml: &str, shared_strings: &[String]) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut cur = xml;
    while let Some(r_pos) = cur.find("<row") {
        let after = &cur[r_pos + 4..];
        let next_ch = after.chars().next();
        if !matches!(next_ch, Some('>') | Some(' ') | Some('\t') | Some('\r') | Some('\n') | Some('/'))
        {
            cur = after;
            continue;
        }
        let Some(tag_close) = after.find('>') else {
            break;
        };
        let header = &after[..tag_close];
        if header.trim_end().ends_with('/') {
            rows.push(Vec::new());
            cur = &after[tag_close + 1..];
            continue;
        }
        let row_body_start = &after[tag_close + 1..];
        let Some(row_end) = row_body_start.find("</row>") else {
            break;
        };
        let row_body = &row_body_start[..row_end];
        cur = &row_body_start[row_end + "</row>".len()..];

        let mut row_cells: Vec<String> = Vec::new();
        let mut c_cur = row_body;
        while let Some(c_pos) = c_cur.find("<c") {
            let c_after = &c_cur[c_pos + 2..];
            let c_next = c_after.chars().next();
            if !matches!(c_next, Some('>') | Some(' ') | Some('\t') | Some('\r') | Some('\n') | Some('/'))
            {
                c_cur = c_after;
                continue;
            }
            let Some(c_close) = c_after.find('>') else {
                break;
            };
            let c_tag_full = &c_cur[c_pos..c_pos + 2 + c_close + 1];
            let self_closing = c_after[..c_close].trim_end().ends_with('/');
            let cell_body = if self_closing {
                c_cur = &c_after[c_close + 1..];
                ""
            } else {
                let inner_start = &c_after[c_close + 1..];
                let Some(c_end) = inner_start.find("</c>") else {
                    break;
                };
                c_cur = &inner_start[c_end + "</c>".len()..];
                &inner_start[..c_end]
            };

            let cell_type = extract_xml_attr(c_tag_full, "t").unwrap_or_default();
            let cell_ref = extract_xml_attr(c_tag_full, "r");
            let val = match cell_type.as_str() {
                "s" => {
                    let idx_str = extract_first_tag_inner(cell_body, "v").unwrap_or_default();
                    idx_str
                        .trim()
                        .parse::<usize>()
                        .ok()
                        .and_then(|i| shared_strings.get(i))
                        .cloned()
                        .unwrap_or_default()
                }
                "inlineStr" => extract_first_tag_inner(cell_body, "is")
                    .map(|is_inner| extract_xml_text_runs(&is_inner))
                    .unwrap_or_default(),
                "str" => extract_first_tag_inner(cell_body, "v")
                    .map(|v| unescape_xml(&v))
                    .unwrap_or_default(),
                "b" => match extract_first_tag_inner(cell_body, "v")
                    .unwrap_or_default()
                    .trim()
                {
                    "1" | "true" | "TRUE" => "TRUE".to_string(),
                    "0" | "false" | "FALSE" => "FALSE".to_string(),
                    other => other.to_string(),
                },
                _ => extract_first_tag_inner(cell_body, "v")
                    .map(|v| unescape_xml(&v))
                    .unwrap_or_default(),
            };

            if let Some(col_idx) = cell_ref.as_deref().and_then(col_letters_to_index) {
                while row_cells.len() <= col_idx {
                    row_cells.push(String::new());
                }
                row_cells[col_idx] = val;
            } else {
                row_cells.push(val);
            }
        }
        rows.push(row_cells);
    }
    rows
}

/// Parses an OpenXML `.xlsx` archive into `(sheet_name, rows)` tuples.
/// Supports shared strings (`t="s"`), inline strings (`t="inlineStr"`), formula strings (`t="str"`),
/// numeric values, and booleans (`t="b"`).
pub fn parse_xlsx_sheets(xlsx_bytes: &[u8]) -> Result<Vec<(String, Vec<Vec<String>>)>, String> {
    let raw_entries = read_zip_entries(xlsx_bytes)?;
    let mut entry_map: HashMap<String, Vec<u8>> = HashMap::with_capacity(raw_entries.len());
    for (name, data) in raw_entries {
        entry_map.insert(name.replace('\\', "/").to_lowercase(), data);
    }

    let shared_strings: Vec<String> = entry_map
        .get("xl/sharedstrings.xml")
        .map(|b| parse_shared_strings(&String::from_utf8_lossy(b)))
        .unwrap_or_default();

    let rels: HashMap<String, String> = entry_map
        .get("xl/_rels/workbook.xml.rels")
        .map(|b| parse_workbook_rels(&String::from_utf8_lossy(b)))
        .unwrap_or_default();

    let sheet_metas: Vec<(String, Option<String>)> = entry_map
        .get("xl/workbook.xml")
        .map(|b| parse_workbook_sheets_meta(&String::from_utf8_lossy(b)))
        .unwrap_or_default();

    let mut result = Vec::new();
    if !sheet_metas.is_empty() {
        for (idx, (name, rid)) in sheet_metas.into_iter().enumerate() {
            let target_path = rid
                .as_deref()
                .and_then(|id| rels.get(id).cloned())
                .unwrap_or_else(|| format!("xl/worksheets/sheet{}.xml", idx + 1));
            if let Some(ws_bytes) = entry_map.get(&target_path) {
                let rows = parse_worksheet_rows(&String::from_utf8_lossy(ws_bytes), &shared_strings);
                result.push((name, rows));
            }
        }
    }

    if result.is_empty() {
        let mut fallback_keys: Vec<String> = entry_map
            .keys()
            .filter(|k| k.starts_with("xl/worksheets/sheet") && k.ends_with(".xml"))
            .cloned()
            .collect();
        fallback_keys.sort();
        for (idx, key) in fallback_keys.into_iter().enumerate() {
            if let Some(ws_bytes) = entry_map.get(&key) {
                let rows = parse_worksheet_rows(&String::from_utf8_lossy(ws_bytes), &shared_strings);
                result.push((format!("Sheet{}", idx + 1), rows));
            }
        }
    }

    if result.is_empty() {
        return Err("No worksheet XML files found in .xlsx archive".to_string());
    }

    Ok(result)
}

// ============================================================================
// RFC 4180 CSV Parser & Header Inspector
// ============================================================================

fn parse_csv_rows(content: &str, delimiter: char) -> Vec<Vec<String>> {
    let input = content.strip_prefix('\u{FEFF}').unwrap_or(content);
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut chars = input.chars().peekable();

    while let Some(ch) = chars.next() {
        if in_quotes {
            if ch == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                field.push(ch);
            }
        } else if ch == '"' && field.trim().is_empty() {
            field.clear();
            in_quotes = true;
        } else if ch == delimiter {
            row.push(field.trim().to_string());
            field.clear();
        } else if ch == '\r' {
            if chars.peek() == Some(&'\n') {
                chars.next();
            }
            row.push(field.trim().to_string());
            field.clear();
            if row.iter().any(|c| !c.is_empty()) {
                rows.push(std::mem::take(&mut row));
            } else {
                row.clear();
            }
        } else if ch == '\n' {
            row.push(field.trim().to_string());
            field.clear();
            if row.iter().any(|c| !c.is_empty()) {
                rows.push(std::mem::take(&mut row));
            } else {
                row.clear();
            }
        } else {
            field.push(ch);
        }
    }

    if !field.is_empty() || !row.is_empty() {
        row.push(field.trim().to_string());
        if row.iter().any(|c| !c.is_empty()) {
            rows.push(row);
        }
    }

    rows
}

fn detect_csv_delimiter(content: &str) -> char {
    let input = content.strip_prefix('\u{FEFF}').unwrap_or(content);
    let sample_lines: Vec<&str> = input
        .lines()
        .filter(|l| !l.trim().is_empty())
        .take(10)
        .collect();
    if sample_lines.is_empty() {
        return ',';
    }

    let candidates = [',', ';', '\t'];
    let mut best_delim = ',';
    let mut best_score = 0usize;

    for delim in candidates {
        let mut counts = Vec::with_capacity(sample_lines.len());
        for line in &sample_lines {
            let mut count = 1usize;
            let mut in_quotes = false;
            for ch in line.chars() {
                if ch == '"' {
                    in_quotes = !in_quotes;
                } else if !in_quotes && ch == delim {
                    count += 1;
                }
            }
            counts.push(count);
        }
        let max_count = counts.iter().copied().max().unwrap_or(1);
        if max_count <= 1 {
            continue;
        }
        let first_count = counts[0];
        let consistent = counts.iter().filter(|&&c| c == first_count).count();
        let score = first_count * 10 + consistent * 5;
        if score > best_score {
            best_score = score;
            best_delim = delim;
        }
    }

    best_delim
}

fn normalize_header_key(h: &str) -> String {
    h.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_lowercase()
}

fn find_header_col(headers_norm: &[String], candidates: &[&str]) -> Option<usize> {
    for cand in candidates {
        if let Some(pos) = headers_norm.iter().position(|h| h == cand) {
            return Some(pos);
        }
    }
    for cand in candidates {
        if cand.len() <= 4 || *cand == "account" || *cand == "name" {
            continue;
        }
        if let Some(pos) = headers_norm.iter().position(|h| h.contains(cand)) {
            return Some(pos);
        }
    }
    None
}

fn find_account_code_col(headers_raw: &[String], headers_norm: &[String]) -> Option<usize> {
    if let Some(pos) = find_header_col(
        headers_norm,
        &["accountnum", "accountnumber", "accnum", "acctnum", "code", "number"],
    ) {
        return Some(pos);
    }
    headers_raw
        .iter()
        .position(|h| h.to_lowercase().contains("account") && h.contains('#'))
}

fn build_mapping_from_headers(headers: &[String], delimiter: String) -> (String, CsvColumnMapping) {
    let norm: Vec<String> = headers.iter().map(|h| normalize_header_key(h)).collect();

    let date_col = find_header_col(
        &norm,
        &["journaldate", "entrydate", "transdate", "txndate", "invoicedate", "billdate", "posteddate", "date"],
    );
    let doc_number_col = find_header_col(
        &norm,
        &["journalno", "entrynumber", "entryno", "docnum", "docnumber", "refno", "refnumber", "invoiceno", "billno", "checknum", "num"],
    );
    let debit_col = find_header_col(&norm, &["debits", "debit", "withdrawal", "outflow"]);
    let credit_col = find_header_col(&norm, &["credits", "credit", "deposit", "inflow"]);
    let amount_col = find_header_col(&norm, &["amount", "itemamount", "total", "balancechange", "amt"]);
    let account_col = find_header_col(
        &norm,
        &["accountname", "account", "category", "accnt", "acct"],
    );
    let offset_account_col = find_header_col(
        &norm,
        &["offsetaccount", "contraaccount", "splitaccount", "bankaccount", "depositto", "transferaccount"],
    );
    let counterparty_col = find_header_col(
        &norm,
        &["customer", "vendor", "supplier", "payee", "entity", "counterparty", "name"],
    );
    let class_col = find_header_col(&norm, &["class", "classname", "department", "location"]);
    let memo_col = find_header_col(&norm, &["memo", "note", "notes", "reference"]);
    let description_col = find_header_col(
        &norm,
        &["description", "itemdescription", "desc", "details", "particulars", "payee"],
    );

    let has_coa_type = find_header_col(&norm, &["detailtype", "accounttype", "type"]).is_some();
    let has_acct_num = find_account_code_col(headers, &norm).is_some();

    let suggested_preset = if account_col.is_some()
        && has_coa_type
        && date_col.is_none()
        && debit_col.is_none()
        && credit_col.is_none()
        && amount_col.is_none()
    {
        "QBO Chart of Accounts".to_string()
    } else if has_acct_num
        && has_coa_type
        && date_col.is_none()
        && debit_col.is_none()
        && credit_col.is_none()
    {
        "QBO Chart of Accounts".to_string()
    } else if (debit_col.is_some() && credit_col.is_some())
        || (doc_number_col.is_some() && account_col.is_some() && (debit_col.is_some() || credit_col.is_some() || amount_col.is_some()))
    {
        "QBO Transaction Detail".to_string()
    } else if date_col.is_some() && (amount_col.is_some() || debit_col.is_some() || credit_col.is_some()) {
        "Bank Statement".to_string()
    } else {
        "Custom".to_string()
    };

    let (eff_amount, eff_debit, eff_credit) = if debit_col.is_some() || credit_col.is_some() {
        (None, debit_col, credit_col)
    } else {
        (amount_col, None, None)
    };

    let mapping = CsvColumnMapping {
        preset_name: suggested_preset.clone(),
        has_header: true,
        delimiter,
        date_col,
        description_col,
        amount_col: eff_amount,
        debit_col: eff_debit,
        credit_col: eff_credit,
        account_col,
        offset_account_col,
        counterparty_col,
        doc_number_col,
        class_col,
        memo_col,
    };

    (suggested_preset, mapping)
}

/// Inspects a CSV file: auto-detects delimiter (`,`, `;`, `\t`), parses headers and up to
/// 5 sample rows using RFC 4180 quoting rules, and suggests a preset + column mapping.
pub fn inspect_csv_headers(content: &str) -> CsvHeaderInspection {
    let delim_char = detect_csv_delimiter(content);
    let delimiter = delim_char.to_string();
    let rows = parse_csv_rows(content, delim_char);
    if rows.is_empty() {
        return CsvHeaderInspection {
            delimiter: delimiter.clone(),
            headers: Vec::new(),
            sample_rows: Vec::new(),
            suggested_preset: "Custom".to_string(),
            suggested_mapping: CsvColumnMapping {
                preset_name: "Custom".to_string(),
                has_header: true,
                delimiter,
                date_col: None,
                description_col: None,
                amount_col: None,
                debit_col: None,
                credit_col: None,
                account_col: None,
                offset_account_col: None,
                counterparty_col: None,
                doc_number_col: None,
                class_col: None,
                memo_col: None,
            },
        };
    }

    let headers = rows[0].clone();
    let sample_rows = rows.iter().skip(1).take(5).cloned().collect();
    let (suggested_preset, suggested_mapping) = build_mapping_from_headers(&headers, delimiter.clone());

    CsvHeaderInspection {
        delimiter,
        headers,
        sample_rows,
        suggested_preset,
        suggested_mapping,
    }
}

// ============================================================================
// Account Staging & Parsing Helpers (mirrors qbx.rs semantics)
// ============================================================================

fn parse_money_cents(raw: &str) -> i64 {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return 0;
    }
    if let Ok(m) = Money::parse_decimal(trimmed) {
        return m.cents();
    }
    let (is_paren_neg, inner) = if trimmed.starts_with('(') && trimmed.ends_with(')') {
        (true, &trimmed[1..trimmed.len() - 1])
    } else {
        (false, trimmed)
    };
    let cleaned: String = inner
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
        .collect();
    if cleaned.is_empty() {
        return 0;
    }
    if let Ok(val) = cleaned.parse::<f64>() {
        let cents = (val * 100.0).round() as i64;
        if is_paren_neg && cents > 0 {
            -cents
        } else {
            cents
        }
    } else {
        0
    }
}

fn parse_flex_date(raw: &str) -> String {
    let s = raw.trim();
    if s.is_empty() {
        return "2026-10-01".to_string();
    }
    if NaiveDate::parse_from_str(s, "%Y-%m-%d").is_ok() {
        return s.to_string();
    }
    for fmt in ["%m/%d/%Y", "%m/%d/%y", "%m-%d-%Y", "%Y/%m/%d", "%Y%m%d"] {
        if let Ok(d) = NaiveDate::parse_from_str(s, fmt) {
            return d.format("%Y-%m-%d").to_string();
        }
    }
    // Excel serial date number (e.g. 46296)
    if let Ok(serial) = s.parse::<f64>() {
        if serial > 1000.0 && serial < 100_000.0 {
            if let Some(base) = NaiveDate::from_ymd_opt(1899, 12, 30) {
                if let Some(d) = base.checked_add_signed(chrono::Duration::days(serial.trunc() as i64)) {
                    return d.format("%Y-%m-%d").to_string();
                }
            }
        }
    }
    "2026-10-01".to_string()
}

fn map_qbo_type_to_subtype(qbo_type: &str, detail_type: &str) -> AccountSubtype {
    let t = qbo_type.trim().to_lowercase();
    let d = detail_type.trim().to_lowercase();
    if d.contains("inventory") {
        return AccountSubtype::Inventory;
    }
    if d.contains("retained earnings") {
        return AccountSubtype::RetainedEarnings;
    }
    if d.contains("opening balance") {
        return AccountSubtype::OpeningBalanceEquity;
    }
    if t.contains("bank") || d.contains("checking") || d.contains("savings") {
        AccountSubtype::Bank
    } else if t.contains("receivable") || t == "ar" {
        AccountSubtype::AccountsReceivable
    } else if t.contains("other current asset") || t == "ocasset" {
        AccountSubtype::OtherCurrentAsset
    } else if t.contains("fixed asset") || t == "fixasset" {
        AccountSubtype::FixedAsset
    } else if t.contains("other asset") || t == "oasset" {
        AccountSubtype::OtherAsset
    } else if t.contains("payable") || t == "ap" {
        AccountSubtype::AccountsPayable
    } else if t.contains("credit card") || t == "ccard" {
        AccountSubtype::CreditCard
    } else if t.contains("other current liab") || t == "ocliab" {
        AccountSubtype::OtherCurrentLiability
    } else if t.contains("long term liab") || t == "ltliab" {
        AccountSubtype::LongTermLiability
    } else if t.contains("equity") {
        AccountSubtype::OwnersEquity
    } else if t.contains("other income") || t == "exinc" {
        AccountSubtype::OtherIncome
    } else if t.contains("income") || t.contains("revenue") || t == "inc" {
        AccountSubtype::Income
    } else if t.contains("cost of goods") || t == "cogs" {
        AccountSubtype::CostOfGoodsSold
    } else if t.contains("other expense") || t == "exexp" {
        AccountSubtype::OtherExpense
    } else {
        AccountSubtype::Expense
    }
}

fn infer_account_subtype(name: &str) -> AccountSubtype {
    let lower = name.to_lowercase();
    if lower.contains("checking") || lower.contains("savings") || lower.contains("bank") || lower.contains("cash") {
        AccountSubtype::Bank
    } else if lower.contains("receivable") {
        AccountSubtype::AccountsReceivable
    } else if lower.contains("undeposited") || lower.contains("prepaid") {
        AccountSubtype::OtherCurrentAsset
    } else if lower.contains("inventory") {
        AccountSubtype::Inventory
    } else if lower.contains("equipment") || lower.contains("depreciation") || lower.contains("furniture") || lower.contains("vehicle") {
        AccountSubtype::FixedAsset
    } else if lower.contains("payable") {
        AccountSubtype::AccountsPayable
    } else if lower.contains("credit card") || lower.contains("visa") || lower.contains("amex") || lower.contains("mastercard") {
        AccountSubtype::CreditCard
    } else if lower.contains("tax payable") || lower.contains("payroll liab") || lower.contains("unearned") {
        AccountSubtype::OtherCurrentLiability
    } else if lower.contains("loan") || lower.contains("note payable") || lower.contains("mortgage") {
        AccountSubtype::LongTermLiability
    } else if lower.contains("retained earnings") {
        AccountSubtype::RetainedEarnings
    } else if lower.contains("opening balance") {
        AccountSubtype::OpeningBalanceEquity
    } else if lower.contains("equity") || lower.contains("capital") || lower.contains("draw") || lower.contains("distribution") {
        AccountSubtype::OwnersEquity
    } else if lower.contains("revenue") || lower.contains("sales") || lower.contains("income") || lower.contains("consulting") || lower.contains("retainer") {
        AccountSubtype::Income
    } else if lower.contains("cogs") || lower.contains("cost of goods") || lower.contains("freight") {
        AccountSubtype::CostOfGoodsSold
    } else {
        AccountSubtype::Expense
    }
}

struct StagingContext {
    existing_by_name: HashMap<String, (String, AccountSubtype)>,
    existing_by_code: HashMap<String, (String, AccountSubtype)>,
    used_codes: HashSet<String>,
    next_by_prefix: HashMap<u32, u32>,
    accounts_map: HashMap<String, StagedQbAccount>,
    entities: Vec<StagedQbEntity>,
    seen_entities: HashSet<(String, String)>,
    transactions: Vec<StagedQbTransaction>,
    warnings: Vec<String>,
}

impl StagingContext {
    fn from_storage(storage: &LedgerStorage) -> LedgerResult<Self> {
        let existing_accounts = storage.list_accounts_with_balances(true, None)?;
        let mut existing_by_name = HashMap::new();
        let mut existing_by_code = HashMap::new();
        let mut used_codes = HashSet::new();
        for acc in &existing_accounts {
            let lower = acc.account.name.to_lowercase();
            existing_by_name.insert(
                lower.clone(),
                (acc.account.code.clone(), acc.account.account_subtype),
            );
            if lower == "accounts receivable (a/r)" {
                existing_by_name.insert(
                    "accounts receivable".to_string(),
                    (acc.account.code.clone(), acc.account.account_subtype),
                );
            } else if lower == "accounts payable (a/p)" {
                existing_by_name.insert(
                    "accounts payable".to_string(),
                    (acc.account.code.clone(), acc.account.account_subtype),
                );
            }
            existing_by_code.insert(
                acc.account.code.clone(),
                (acc.account.name.clone(), acc.account.account_subtype),
            );
            used_codes.insert(acc.account.code.clone());
        }
        let mut next_by_prefix = HashMap::new();
        for base in [1000u32, 2000, 3000, 4000, 5000, 6000] {
            next_by_prefix.insert(base, base + 10);
        }
        Ok(Self {
            existing_by_name,
            existing_by_code,
            used_codes,
            next_by_prefix,
            accounts_map: HashMap::new(),
            entities: Vec::new(),
            seen_entities: HashSet::new(),
            transactions: Vec::new(),
            warnings: Vec::new(),
        })
    }

    fn assign_code(&mut self, explicit_code: Option<&str>, subtype: AccountSubtype) -> String {
        if let Some(c) = explicit_code {
            let trimmed = c.trim();
            if !trimmed.is_empty() && !self.used_codes.contains(trimmed) {
                self.used_codes.insert(trimmed.to_string());
                return trimmed.to_string();
            }
        }
        let base = match subtype {
            AccountSubtype::CostOfGoodsSold => 5000,
            _ => match subtype.account_type() {
                AccountType::Asset => 1000,
                AccountType::Liability => 2000,
                AccountType::Equity => 3000,
                AccountType::Revenue => 4000,
                AccountType::Expense => 6000,
            },
        };
        let counter = self.next_by_prefix.entry(base).or_insert(base + 10);
        loop {
            let candidate = counter.to_string();
            *counter += 10;
            if !self.used_codes.contains(&candidate) {
                self.used_codes.insert(candidate.clone());
                return candidate;
            }
        }
    }

    fn resolve_or_stage_account(
        &mut self,
        name: &str,
        explicit_code: Option<&str>,
        hint_subtype: Option<AccountSubtype>,
        description: Option<&str>,
        opening_balance_cents: i64,
    ) -> StagedQbAccount {
        let trimmed_name = name.trim();
        let key = trimmed_name.to_lowercase();
        if let Some(staged) = self.accounts_map.get_mut(&key) {
            if opening_balance_cents != 0 && staged.opening_balance_cents == 0 {
                staged.opening_balance_cents = opening_balance_cents;
            }
            return staged.clone();
        }

        if let Some((code, subtype)) = self.existing_by_name.get(&key).cloned() {
            let acc_type = subtype.account_type();
            let staged = StagedQbAccount {
                code,
                name: trimmed_name.to_string(),
                subtype,
                account_type: acc_type,
                normal_balance: acc_type.normal_balance(),
                description: description
                    .filter(|d| !d.trim().is_empty())
                    .unwrap_or("Matched existing Ledger account")
                    .to_string(),
                opening_balance_cents,
                exists_in_ledger: true,
            };
            self.accounts_map.insert(key, staged.clone());
            return staged;
        }

        let subtype = hint_subtype.unwrap_or_else(|| infer_account_subtype(trimmed_name));

        if let Some(c) = explicit_code {
            let tc = c.trim();
            if let Some((ex_name, ex_subtype)) = self.existing_by_code.get(tc).cloned() {
                if ex_subtype == subtype && !self.accounts_map.values().any(|a| a.code == tc) {
                    let acc_type = ex_subtype.account_type();
                    let staged = StagedQbAccount {
                        code: tc.to_string(),
                        name: ex_name,
                        subtype: ex_subtype,
                        account_type: acc_type,
                        normal_balance: acc_type.normal_balance(),
                        description: description
                            .filter(|d| !d.trim().is_empty())
                            .unwrap_or("Matched existing Ledger account by code")
                            .to_string(),
                        opening_balance_cents,
                        exists_in_ledger: true,
                    };
                    self.accounts_map.insert(key, staged.clone());
                    return staged;
                }
            }
        }

        let code = self.assign_code(explicit_code, subtype);
        let acc_type = subtype.account_type();
        let staged = StagedQbAccount {
            code,
            name: trimmed_name.to_string(),
            subtype,
            account_type: acc_type,
            normal_balance: acc_type.normal_balance(),
            description: description
                .filter(|d| !d.trim().is_empty())
                .unwrap_or("Imported from QBO/Excel")
                .to_string(),
            opening_balance_cents,
            exists_in_ledger: false,
        };
        self.accounts_map.insert(key, staged.clone());
        staged
    }

    fn push_entity(&mut self, kind: &str, name: &str, company_name: &str, details: &str) {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return;
        }
        let key = (kind.to_uppercase(), trimmed.to_lowercase());
        if self.seen_entities.insert(key) {
            self.entities.push(StagedQbEntity {
                entity_kind: kind.to_uppercase(),
                name: trimmed.to_string(),
                company_name: company_name.trim().to_string(),
                details: details.trim().to_string(),
            });
        }
    }

    fn finalize(self, file_name: &str, detected_format: &str) -> QbImportPreview {
        let mut accounts: Vec<StagedQbAccount> = self.accounts_map.into_values().collect();
        accounts.sort_by(|a, b| a.code.cmp(&b.code));
        let total_debit_cents: i64 = self.transactions.iter().map(|t| t.total_debit_cents).sum();
        let total_credit_cents: i64 = self.transactions.iter().map(|t| t.total_credit_cents).sum();
        let diff = (total_debit_cents - total_credit_cents).abs();

        QbImportPreview {
            file_name: file_name.to_string(),
            detected_format: detected_format.to_string(),
            accounts,
            entities: self.entities,
            transactions: self.transactions,
            total_debit_cents,
            total_credit_cents,
            trial_balance_discrepancy_cents: diff,
            is_balanced: diff == 0,
            warnings: self.warnings,
            is_encrypted: false,
            encryption_status: "NONE".to_string(),
            encryption_cipher: None,
        }
    }
}

fn cell_at(row: &[String], col: Option<usize>) -> &str {
    col.and_then(|i| row.get(i))
        .map(|s| s.trim())
        .unwrap_or("")
}

fn stage_coa_rows(ctx: &mut StagingContext, rows: &[Vec<String>]) {
    if rows.len() < 2 {
        return;
    }
    let norm: Vec<String> = rows[0].iter().map(|h| normalize_header_key(h)).collect();
    let resolved_code_col = find_account_code_col(&rows[0], &norm);
    let mut resolved_name_col = find_header_col(&norm, &["accountname", "name", "account"]);
    if resolved_name_col == resolved_code_col {
        resolved_name_col = norm.iter().position(|h| h.contains("name"));
    }
    let type_col = find_header_col(&norm, &["type", "accounttype", "accnttype"]);
    let detail_col = find_header_col(&norm, &["detailtype", "subtype"]);
    let desc_col = find_header_col(&norm, &["description", "desc"]);
    let bal_col = find_header_col(&norm, &["balance", "openingbalance"]);

    for row in rows.iter().skip(1) {
        let name = cell_at(row, resolved_name_col);
        if name.is_empty() || name.eq_ignore_ascii_case("total") {
            continue;
        }
        let code = cell_at(row, resolved_code_col);
        let qbo_type = cell_at(row, type_col);
        let detail = cell_at(row, detail_col);
        let desc = cell_at(row, desc_col);
        let bal_cents = parse_money_cents(cell_at(row, bal_col));
        let subtype = if !qbo_type.is_empty() || !detail.is_empty() {
            Some(map_qbo_type_to_subtype(qbo_type, detail))
        } else {
            None
        };
        ctx.resolve_or_stage_account(
            name,
            if code.is_empty() { None } else { Some(code) },
            subtype,
            Some(desc),
            bal_cents,
        );
    }
}

fn stage_customer_rows(ctx: &mut StagingContext, rows: &[Vec<String>]) {
    if rows.len() < 2 {
        return;
    }
    let norm: Vec<String> = rows[0].iter().map(|h| normalize_header_key(h)).collect();
    let name_col = find_header_col(&norm, &["name", "customer", "displayname", "customername"]);
    let company_col = find_header_col(&norm, &["company", "companyname"]);
    let addr_col = find_header_col(&norm, &["billingstreet", "street", "address", "baddr1"]);
    let email_col = find_header_col(&norm, &["email"]);
    for row in rows.iter().skip(1) {
        let name = cell_at(row, name_col);
        if name.is_empty() {
            continue;
        }
        let company = cell_at(row, company_col);
        let addr = cell_at(row, addr_col);
        let email = cell_at(row, email_col);
        let details = if !addr.is_empty() { addr } else { email };
        ctx.push_entity("CUSTOMER", name, company, details);
    }
}

fn stage_vendor_rows(ctx: &mut StagingContext, rows: &[Vec<String>]) {
    if rows.len() < 2 {
        return;
    }
    let norm: Vec<String> = rows[0].iter().map(|h| normalize_header_key(h)).collect();
    let name_col = find_header_col(&norm, &["vendor", "supplier", "name", "displayname"]);
    let company_col = find_header_col(&norm, &["company", "companyname"]);
    let addr_col = find_header_col(&norm, &["address", "street", "addr1"]);
    let email_col = find_header_col(&norm, &["email"]);
    for row in rows.iter().skip(1) {
        let name = cell_at(row, name_col);
        if name.is_empty() {
            continue;
        }
        let company = cell_at(row, company_col);
        let addr = cell_at(row, addr_col);
        let email = cell_at(row, email_col);
        let details = if !addr.is_empty() { addr } else { email };
        ctx.push_entity("VENDOR", name, company, details);
    }
}

fn stage_item_rows(ctx: &mut StagingContext, rows: &[Vec<String>]) {
    if rows.len() < 2 {
        return;
    }
    let norm: Vec<String> = rows[0].iter().map(|h| normalize_header_key(h)).collect();
    let name_col = find_header_col(&norm, &["productservicename", "itemname", "name", "product"]);
    let type_col = find_header_col(&norm, &["type", "itemtype"]);
    let desc_col = find_header_col(&norm, &["salesdescription", "description", "desc"]);
    let price_col = find_header_col(&norm, &["salespricerate", "salesprice", "price", "rate"]);
    let cost_col = find_header_col(&norm, &["purchasecost", "cost"]);
    let qoh_col = find_header_col(&norm, &["quantityonhand", "qoh", "qty"]);

    for row in rows.iter().skip(1) {
        let name = cell_at(row, name_col);
        if name.is_empty() {
            continue;
        }
        let item_type = cell_at(row, type_col);
        let desc = cell_at(row, desc_col);
        let price = cell_at(row, price_col);
        let cost = cell_at(row, cost_col);
        let qoh = cell_at(row, qoh_col);

        let mut details = if !price.is_empty() && !desc.is_empty() {
            format!("{} | ${}", desc, price)
        } else if !price.is_empty() {
            format!("${}", price)
        } else {
            desc.to_string()
        };
        if !cost.is_empty() {
            details.push_str(&format!(" | COST:${}", cost));
        }
        if !qoh.is_empty() {
            details.push_str(&format!(" | QOH:{}", qoh));
        }
        ctx.push_entity("ITEM", name, item_type, &details);
    }
}

fn stage_journal_rows(ctx: &mut StagingContext, rows: &[Vec<String>], default_prefix: &str) -> usize {
    if rows.len() < 2 {
        return 0;
    }
    let norm: Vec<String> = rows[0].iter().map(|h| normalize_header_key(h)).collect();
    let num_col = find_header_col(&norm, &["journalno", "entry", "entryno", "entrynumber", "docnum", "refno", "num"]);
    let date_col = find_header_col(&norm, &["journaldate", "entrydate", "date", "txndate"]);
    let memo_col = find_header_col(&norm, &["memo", "notes"]);
    let eff_code_col = find_account_code_col(&rows[0], &norm);
    let acc_col = find_header_col(&norm, &["accountname", "account", "category", "accnt"]);
    let dr_col = find_header_col(&norm, &["debits", "debit"]);
    let cr_col = find_header_col(&norm, &["credits", "credit"]);
    let desc_col = find_header_col(&norm, &["description", "desc", "linedescription"]);
    let name_col = find_header_col(&norm, &["name", "entity", "customer", "vendor", "payee"]);
    let src_col = find_header_col(&norm, &["sourcetype", "trnstype", "type"]);
    let class_col = find_header_col(&norm, &["class", "classname"]);

    let mut grouped: HashMap<String, StagedQbTransaction> = HashMap::new();
    let mut order: Vec<String> = Vec::new();

    for (idx, row) in rows.iter().skip(1).enumerate() {
        let acc_name = cell_at(row, acc_col);
        let dr = parse_money_cents(cell_at(row, dr_col));
        let cr = parse_money_cents(cell_at(row, cr_col));
        if acc_name.is_empty() || (dr == 0 && cr == 0) {
            continue;
        }
        let raw_num = cell_at(row, num_col);
        let entry_num = if raw_num.is_empty() {
            format!("{}-{:04}", default_prefix, idx + 1)
        } else {
            raw_num.to_string()
        };
        let date = parse_flex_date(cell_at(row, date_col));
        let memo = cell_at(row, memo_col);
        let desc = cell_at(row, desc_col);
        let entity = cell_at(row, name_col);
        let class_name = cell_at(row, class_col);
        let src_type = cell_at(row, src_col);
        let acc_code = cell_at(row, eff_code_col);

        let staged_acc = ctx.resolve_or_stage_account(
            acc_name,
            if acc_code.is_empty() { None } else { Some(acc_code) },
            None,
            None,
            0,
        );

        let (norm_dr, norm_cr) = if dr >= 0 && cr >= 0 {
            (dr, cr)
        } else if dr < 0 {
            (0, dr.abs())
        } else {
            (cr.abs(), 0)
        };

        let tx = grouped.entry(entry_num.clone()).or_insert_with(|| {
            order.push(entry_num.clone());
            StagedQbTransaction {
                entry_number: entry_num,
                entry_date: date,
                trns_type: if src_type.is_empty() {
                    "GENERAL_JOURNAL".to_string()
                } else {
                    src_type.to_string()
                },
                memo: if !memo.is_empty() {
                    memo.to_string()
                } else {
                    desc.to_string()
                },
                lines: Vec::new(),
                total_debit_cents: 0,
                total_credit_cents: 0,
                is_balanced: false,
            }
        });

        tx.lines.push(StagedQbLine {
            account_code: staged_acc.code,
            account_name: staged_acc.name,
            description: if !desc.is_empty() {
                desc.to_string()
            } else {
                memo.to_string()
            },
            entity_name: if entity.is_empty() {
                None
            } else {
                Some(entity.to_string())
            },
            class_name: if class_name.is_empty() {
                None
            } else {
                Some(class_name.to_string())
            },
            debit_cents: norm_dr,
            credit_cents: norm_cr,
        });
    }

    let mut staged_count = 0usize;
    for num in order {
        if let Some(mut tx) = grouped.remove(&num) {
            tx.total_debit_cents = tx.lines.iter().map(|l| l.debit_cents).sum();
            tx.total_credit_cents = tx.lines.iter().map(|l| l.credit_cents).sum();
            tx.is_balanced = tx.lines.len() >= 2
                && tx.total_debit_cents > 0
                && tx.total_debit_cents == tx.total_credit_cents;
            if !tx.is_balanced {
                ctx.warnings.push(format!(
                    "Transaction {} Debits ({}) != Credits ({})",
                    tx.entry_number, tx.total_debit_cents, tx.total_credit_cents
                ));
            }
            ctx.transactions.push(tx);
            staged_count += 1;
        }
    }
    staged_count
}

fn stage_invoice_rows(ctx: &mut StagingContext, rows: &[Vec<String>], synthesize_tx: bool) {
    if rows.len() < 2 {
        return;
    }
    let norm: Vec<String> = rows[0].iter().map(|h| normalize_header_key(h)).collect();
    let num_col = find_header_col(&norm, &["invoiceno", "invoicenumber", "num"]);
    let cust_col = find_header_col(&norm, &["customer", "customername", "name"]);
    let date_col = find_header_col(&norm, &["invoicedate", "date"]);
    let memo_col = find_header_col(&norm, &["memo", "notes"]);
    let item_col = find_header_col(&norm, &["itemproductservice", "item", "productservice"]);
    let desc_col = find_header_col(&norm, &["itemdescription", "description", "desc"]);
    let amt_col = find_header_col(&norm, &["itemamount", "amount", "total"]);

    let mut grouped: HashMap<String, (String, String, String, Vec<(String, String, i64)>)> =
        HashMap::new();
    let mut order: Vec<String> = Vec::new();

    for (idx, row) in rows.iter().skip(1).enumerate() {
        let customer = cell_at(row, cust_col);
        if !customer.is_empty() {
            ctx.push_entity("CUSTOMER", customer, "", "Referenced in Invoices");
        }
        let item = cell_at(row, item_col);
        if !item.is_empty() && !item.eq_ignore_ascii_case("services") {
            ctx.push_entity("ITEM", item, "Service", "Referenced in Invoices");
        }
        if !synthesize_tx {
            continue;
        }
        let amt = parse_money_cents(cell_at(row, amt_col));
        if amt <= 0 {
            continue;
        }
        let inv_no = {
            let r = cell_at(row, num_col);
            if r.is_empty() {
                format!("INV-{:04}", idx + 1)
            } else {
                r.to_string()
            }
        };
        let date = parse_flex_date(cell_at(row, date_col));
        let memo = cell_at(row, memo_col);
        let desc = cell_at(row, desc_col);
        let entry = grouped.entry(inv_no.clone()).or_insert_with(|| {
            order.push(inv_no);
            (date, customer.to_string(), memo.to_string(), Vec::new())
        });
        entry.3.push((
            item.to_string(),
            if desc.is_empty() { item.to_string() } else { desc.to_string() },
            amt,
        ));
    }

    if !synthesize_tx || order.is_empty() {
        return;
    }
    let ar_acc = ctx.resolve_or_stage_account(
        "Accounts Receivable (A/R)",
        None,
        Some(AccountSubtype::AccountsReceivable),
        None,
        0,
    );
    let rev_acc = ctx.resolve_or_stage_account(
        "Service & Consulting Revenue",
        None,
        Some(AccountSubtype::Income),
        None,
        0,
    );

    for inv_no in order {
        if let Some((date, customer, memo, lines)) = grouped.remove(&inv_no) {
            let total: i64 = lines.iter().map(|(_, _, a)| *a).sum();
            let mut staged_lines = Vec::with_capacity(lines.len() + 1);
            staged_lines.push(StagedQbLine {
                account_code: ar_acc.code.clone(),
                account_name: ar_acc.name.clone(),
                description: if memo.is_empty() {
                    format!("Invoice {}", inv_no)
                } else {
                    memo.clone()
                },
                entity_name: if customer.is_empty() {
                    None
                } else {
                    Some(customer.clone())
                },
                class_name: None,
                debit_cents: total,
                credit_cents: 0,
            });
            for (_item, desc, amt) in lines {
                staged_lines.push(StagedQbLine {
                    account_code: rev_acc.code.clone(),
                    account_name: rev_acc.name.clone(),
                    description: desc,
                    entity_name: if customer.is_empty() {
                        None
                    } else {
                        Some(customer.clone())
                    },
                    class_name: None,
                    debit_cents: 0,
                    credit_cents: amt,
                });
            }
            ctx.transactions.push(StagedQbTransaction {
                entry_number: inv_no,
                entry_date: date,
                trns_type: "INVOICE".to_string(),
                memo: if memo.is_empty() { customer } else { memo },
                lines: staged_lines,
                total_debit_cents: total,
                total_credit_cents: total,
                is_balanced: total > 0,
            });
        }
    }
}

fn stage_bill_rows(ctx: &mut StagingContext, rows: &[Vec<String>], synthesize_tx: bool) {
    if rows.len() < 2 {
        return;
    }
    let norm: Vec<String> = rows[0].iter().map(|h| normalize_header_key(h)).collect();
    let num_col = find_header_col(&norm, &["billno", "billnumber", "num"]);
    let vend_col = find_header_col(&norm, &["supplier", "vendor", "vendorname", "name"]);
    let date_col = find_header_col(&norm, &["billdate", "date"]);
    let memo_col = find_header_col(&norm, &["memo", "notes"]);
    let cat_col = find_header_col(&norm, &["category", "account", "expenseaccount"]);
    let desc_col = find_header_col(&norm, &["description", "desc"]);
    let amt_col = find_header_col(&norm, &["amount", "total"]);

    let mut grouped: HashMap<String, (String, String, String, Vec<(String, String, i64)>)> =
        HashMap::new();
    let mut order: Vec<String> = Vec::new();

    for (idx, row) in rows.iter().skip(1).enumerate() {
        let vendor = cell_at(row, vend_col);
        if !vendor.is_empty() {
            ctx.push_entity("VENDOR", vendor, "", "Referenced in Bills");
        }
        if !synthesize_tx {
            continue;
        }
        let amt = parse_money_cents(cell_at(row, amt_col));
        if amt <= 0 {
            continue;
        }
        let bill_no = {
            let r = cell_at(row, num_col);
            if r.is_empty() {
                format!("BILL-{:04}", idx + 1)
            } else {
                r.to_string()
            }
        };
        let date = parse_flex_date(cell_at(row, date_col));
        let memo = cell_at(row, memo_col);
        let cat = cell_at(row, cat_col);
        let desc = cell_at(row, desc_col);
        let entry = grouped.entry(bill_no.clone()).or_insert_with(|| {
            order.push(bill_no);
            (date, vendor.to_string(), memo.to_string(), Vec::new())
        });
        entry.3.push((
            if cat.is_empty() {
                "Uncategorized Expense".to_string()
            } else {
                cat.to_string()
            },
            desc.to_string(),
            amt,
        ));
    }

    if !synthesize_tx || order.is_empty() {
        return;
    }
    let ap_acc = ctx.resolve_or_stage_account(
        "Accounts Payable (A/P)",
        None,
        Some(AccountSubtype::AccountsPayable),
        None,
        0,
    );

    for bill_no in order {
        if let Some((date, vendor, memo, lines)) = grouped.remove(&bill_no) {
            let total: i64 = lines.iter().map(|(_, _, a)| *a).sum();
            let mut staged_lines = Vec::with_capacity(lines.len() + 1);
            for (cat, desc, amt) in lines {
                let exp_acc = ctx.resolve_or_stage_account(
                    &cat,
                    None,
                    Some(AccountSubtype::Expense),
                    None,
                    0,
                );
                staged_lines.push(StagedQbLine {
                    account_code: exp_acc.code,
                    account_name: exp_acc.name,
                    description: if desc.is_empty() { memo.clone() } else { desc },
                    entity_name: if vendor.is_empty() {
                        None
                    } else {
                        Some(vendor.clone())
                    },
                    class_name: None,
                    debit_cents: amt,
                    credit_cents: 0,
                });
            }
            staged_lines.push(StagedQbLine {
                account_code: ap_acc.code.clone(),
                account_name: ap_acc.name.clone(),
                description: if memo.is_empty() {
                    format!("Bill {}", bill_no)
                } else {
                    memo.clone()
                },
                entity_name: if vendor.is_empty() {
                    None
                } else {
                    Some(vendor.clone())
                },
                class_name: None,
                debit_cents: 0,
                credit_cents: total,
            });
            ctx.transactions.push(StagedQbTransaction {
                entry_number: bill_no,
                entry_date: date,
                trns_type: "BILL".to_string(),
                memo: if memo.is_empty() { vendor } else { memo },
                lines: staged_lines,
                total_debit_cents: total,
                total_credit_cents: total,
                is_balanced: total > 0,
            });
        }
    }
}

fn stage_trial_balance_accounts(ctx: &mut StagingContext, rows: &[Vec<String>]) {
    if rows.len() < 2 {
        return;
    }
    let norm: Vec<String> = rows[0].iter().map(|h| normalize_header_key(h)).collect();
    let code_col = find_account_code_col(&rows[0], &norm);
    let name_col = find_header_col(&norm, &["accountname", "name"]);
    let type_col = find_header_col(&norm, &["accounttype", "type"]);
    let dr_col = find_header_col(&norm, &["debit", "debits"]);
    let cr_col = find_header_col(&norm, &["credit", "credits"]);

    for row in rows.iter().skip(1) {
        let name = cell_at(row, name_col);
        if name.is_empty() || name.eq_ignore_ascii_case("total") {
            continue;
        }
        let code = cell_at(row, code_col);
        let qbo_type = cell_at(row, type_col);
        let dr = parse_money_cents(cell_at(row, dr_col));
        let cr = parse_money_cents(cell_at(row, cr_col));
        let subtype = if !qbo_type.is_empty() {
            Some(map_qbo_type_to_subtype(qbo_type, ""))
        } else {
            None
        };
        let opening = if dr != 0 { dr } else { cr };
        ctx.resolve_or_stage_account(
            name,
            if code.is_empty() { None } else { Some(code) },
            subtype,
            None,
            opening,
        );
    }
}

fn classify_table_kind(label: &str, headers: &[String]) -> &'static str {
    let lower_label = label.to_lowercase();
    let norm: Vec<String> = headers.iter().map(|h| normalize_header_key(h)).collect();

    if lower_label.contains("chart") || lower_label.contains("coa") {
        return "COA";
    }
    if lower_label.contains("customer") {
        return "CUSTOMER";
    }
    if lower_label.contains("vendor") || lower_label.contains("supplier") {
        return "VENDOR";
    }
    if lower_label.contains("product") || lower_label.contains("service") || lower_label.contains("item") {
        return "ITEM";
    }
    if lower_label.contains("trial balance") || lower_label.contains("trial_balance") {
        return "TRIAL_BALANCE";
    }
    if lower_label.contains("journal") || lower_label.contains("general ledger") || lower_label.contains("general_ledger") {
        return "JOURNAL";
    }
    if lower_label.contains("invoice") {
        return "INVOICE";
    }
    if lower_label.contains("bill") {
        return "BILL";
    }

    // Header-based fallback
    if norm.iter().any(|h| h == "detailtype") {
        "COA"
    } else if norm.iter().any(|h| h == "invoiceno") {
        "INVOICE"
    } else if norm.iter().any(|h| h == "billno") {
        "BILL"
    } else if norm.iter().any(|h| h == "journalno" || h == "entryno" || h == "entrynumber") {
        "JOURNAL"
    } else if norm.iter().any(|h| h == "debits" || h == "debit")
        && norm.iter().any(|h| h == "credits" || h == "credit")
        && norm.iter().any(|h| h.contains("date"))
    {
        "JOURNAL"
    } else if norm.iter().any(|h| h.contains("productservice")) {
        "ITEM"
    } else if norm.iter().any(|h| h.contains("track1099") || h == "supplier") {
        "VENDOR"
    } else if norm.iter().any(|h| h.contains("creditlimit") || h.contains("billingstreet")) {
        "CUSTOMER"
    } else {
        "UNKNOWN"
    }
}

fn process_named_tables(
    ctx: &mut StagingContext,
    mut tables: Vec<(String, Vec<Vec<String>>)>,
) {
    tables.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));

    let mut journal_tables = Vec::new();
    let mut invoice_tables = Vec::new();
    let mut bill_tables = Vec::new();
    let mut tb_tables = Vec::new();
    let mut unknown_tables = Vec::new();

    // Pass 1: master lists (Chart of Accounts, Customers, Vendors, Items)
    for (label, rows) in tables {
        if rows.is_empty() {
            continue;
        }
        match classify_table_kind(&label, &rows[0]) {
            "COA" => stage_coa_rows(ctx, &rows),
            "CUSTOMER" => stage_customer_rows(ctx, &rows),
            "VENDOR" => stage_vendor_rows(ctx, &rows),
            "ITEM" => stage_item_rows(ctx, &rows),
            "JOURNAL" => journal_tables.push((label, rows)),
            "INVOICE" => invoice_tables.push((label, rows)),
            "BILL" => bill_tables.push((label, rows)),
            "TRIAL_BALANCE" => tb_tables.push((label, rows)),
            _ => unknown_tables.push((label, rows)),
        }
    }

    // Pass 2: Trial Balance accounts (only fill any not already staged from COA)
    for (_label, rows) in tb_tables {
        stage_trial_balance_accounts(ctx, &rows);
    }

    // Pass 3: Journal / General Ledger transactions
    let mut gl_tx_count = 0usize;
    for (label, rows) in journal_tables {
        let count = stage_journal_rows(ctx, &rows, "GL");
        if count > 0 {
            gl_tx_count += count;
        } else if rows.len() > 1 {
            ctx.warnings
                .push(format!("No transaction lines parsed from '{}'.", label));
        }
    }

    // Pass 4: Invoices & Bills — always harvest entities; synthesize transactions only if no GL present
    let synthesize_subledger = gl_tx_count == 0;
    for (label, rows) in invoice_tables {
        stage_invoice_rows(ctx, &rows, synthesize_subledger);
        if !synthesize_subledger && rows.len() > 1 {
            ctx.warnings.push(format!(
                "Harvested entities from '{}'; skipped duplicate invoice journal staging because balanced Journal/GL entries are present.",
                label
            ));
        }
    }
    for (label, rows) in bill_tables {
        stage_bill_rows(ctx, &rows, synthesize_subledger);
        if !synthesize_subledger && rows.len() > 1 {
            ctx.warnings.push(format!(
                "Harvested entities from '{}'; skipped duplicate bill journal staging because balanced Journal/GL entries are present.",
                label
            ));
        }
    }

    // Pass 5: Fallback custom mapping for unknown sheets if no transactions staged yet
    if ctx.transactions.is_empty() {
        for (_label, rows) in unknown_tables {
            if rows.len() < 2 {
                continue;
            }
            let (_preset, mapping) = build_mapping_from_headers(&rows[0], ",".to_string());
            if mapping.amount_col.is_some() || mapping.debit_col.is_some() || mapping.credit_col.is_some() {
                stage_mapped_rows(ctx, &rows, &mapping);
            }
        }
    }
}

fn stage_mapped_rows(
    ctx: &mut StagingContext,
    rows: &[Vec<String>],
    mapping: &CsvColumnMapping,
) {
    let data_rows: &[Vec<String>] = if mapping.has_header && !rows.is_empty() {
        &rows[1..]
    } else {
        rows
    };

    if data_rows.is_empty() {
        return;
    }

    let has_debit_credit = mapping.debit_col.is_some() || mapping.credit_col.is_some();
    let has_amount = mapping.amount_col.is_some();

    // COA-only mapping (no amount or debit/credit columns)
    if !has_debit_credit && !has_amount && mapping.account_col.is_some() {
        for row in data_rows {
            let name = cell_at(row, mapping.account_col);
            if name.is_empty() {
                continue;
            }
            let desc = cell_at(row, mapping.description_col);
            ctx.resolve_or_stage_account(name, None, None, Some(desc), 0);
        }
        return;
    }

    // Multi-line double-entry mode: doc_number + account + separate debit/credit, no offset account
    if has_debit_credit
        && !has_amount
        && mapping.doc_number_col.is_some()
        && mapping.account_col.is_some()
        && mapping.offset_account_col.is_none()
    {
        let mut grouped: HashMap<String, StagedQbTransaction> = HashMap::new();
        let mut order: Vec<String> = Vec::new();
        for (idx, row) in data_rows.iter().enumerate() {
            let acc_name = cell_at(row, mapping.account_col);
            let dr = parse_money_cents(cell_at(row, mapping.debit_col));
            let cr = parse_money_cents(cell_at(row, mapping.credit_col));
            if acc_name.is_empty() || (dr == 0 && cr == 0) {
                continue;
            }
            let raw_doc = cell_at(row, mapping.doc_number_col);
            let entry_num = if raw_doc.is_empty() {
                format!("CSV-{:04}", idx + 1)
            } else {
                raw_doc.to_string()
            };
            let date = parse_flex_date(cell_at(row, mapping.date_col));
            let desc = cell_at(row, mapping.description_col);
            let memo = cell_at(row, mapping.memo_col);
            let entity = cell_at(row, mapping.counterparty_col);
            let class_name = cell_at(row, mapping.class_col);
            let line_desc = if !desc.is_empty() { desc } else { memo };

            let staged_acc = ctx.resolve_or_stage_account(acc_name, None, None, None, 0);
            let (norm_dr, norm_cr) = if dr >= 0 && cr >= 0 {
                (dr, cr)
            } else if dr < 0 {
                (0, dr.abs())
            } else {
                (cr.abs(), 0)
            };

            let tx = grouped.entry(entry_num.clone()).or_insert_with(|| {
                order.push(entry_num.clone());
                StagedQbTransaction {
                    entry_number: entry_num,
                    entry_date: date,
                    trns_type: "GENERAL_JOURNAL".to_string(),
                    memo: if !memo.is_empty() {
                        memo.to_string()
                    } else {
                        desc.to_string()
                    },
                    lines: Vec::new(),
                    total_debit_cents: 0,
                    total_credit_cents: 0,
                    is_balanced: false,
                }
            });
            tx.lines.push(StagedQbLine {
                account_code: staged_acc.code,
                account_name: staged_acc.name,
                description: line_desc.to_string(),
                entity_name: if entity.is_empty() {
                    None
                } else {
                    Some(entity.to_string())
                },
                class_name: if class_name.is_empty() {
                    None
                } else {
                    Some(class_name.to_string())
                },
                debit_cents: norm_dr,
                credit_cents: norm_cr,
            });
        }
        for num in order {
            if let Some(mut tx) = grouped.remove(&num) {
                tx.total_debit_cents = tx.lines.iter().map(|l| l.debit_cents).sum();
                tx.total_credit_cents = tx.lines.iter().map(|l| l.credit_cents).sum();
                tx.is_balanced = tx.lines.len() >= 2
                    && tx.total_debit_cents > 0
                    && tx.total_debit_cents == tx.total_credit_cents;
                if !tx.is_balanced {
                    ctx.warnings.push(format!(
                        "Entry {} is unbalanced (debits {} vs credits {})",
                        tx.entry_number, tx.total_debit_cents, tx.total_credit_cents
                    ));
                }
                ctx.transactions.push(tx);
            }
        }
        return;
    }

    // Single-row balanced mode (signed amount_col OR debit_col/credit_col with offset)
    let mut used_nums: HashSet<String> = HashSet::new();
    for (idx, row) in data_rows.iter().enumerate() {
        let signed_cents = if has_amount {
            parse_money_cents(cell_at(row, mapping.amount_col))
        } else {
            let dr = parse_money_cents(cell_at(row, mapping.debit_col));
            let cr = parse_money_cents(cell_at(row, mapping.credit_col));
            dr - cr
        };
        if signed_cents == 0 {
            continue;
        }

        let date = parse_flex_date(cell_at(row, mapping.date_col));
        let desc = cell_at(row, mapping.description_col);
        let memo = cell_at(row, mapping.memo_col);
        let entity = cell_at(row, mapping.counterparty_col);
        let class_name = cell_at(row, mapping.class_col);

        let full_memo = match (desc.is_empty(), memo.is_empty()) {
            (false, false) if desc != memo => format!("{} — {}", desc, memo),
            (false, _) => desc.to_string(),
            (_, false) => memo.to_string(),
            _ => entity.to_string(),
        };

        let base_num = {
            let doc = cell_at(row, mapping.doc_number_col);
            if doc.is_empty() {
                format!("CSV-{:04}", idx + 1)
            } else {
                doc.to_string()
            }
        };
        let mut entry_num = base_num.clone();
        let mut dup_idx = 2usize;
        while !used_nums.insert(entry_num.clone()) {
            entry_num = format!("{}-{}", base_num, dup_idx);
            dup_idx += 1;
        }

        let primary_name = {
            let raw = cell_at(row, mapping.account_col);
            if raw.is_empty() {
                "Operating Checking"
            } else {
                raw
            }
        };
        let primary_hint = if cell_at(row, mapping.account_col).is_empty() {
            Some(AccountSubtype::Bank)
        } else {
            None
        };
        let primary_acc = ctx.resolve_or_stage_account(primary_name, None, primary_hint, None, 0);

        let offset_raw = cell_at(row, mapping.offset_account_col);
        let (offset_name, offset_hint) = if !offset_raw.is_empty() {
            (offset_raw, None)
        } else if signed_cents > 0 {
            ("Uncategorized Income", Some(AccountSubtype::OtherIncome))
        } else {
            ("Uncategorized Expense", Some(AccountSubtype::Expense))
        };
        let offset_acc = ctx.resolve_or_stage_account(offset_name, None, offset_hint, None, 0);

        if !entity.is_empty() {
            let kind = if signed_cents > 0 { "CUSTOMER" } else { "VENDOR" };
            ctx.push_entity(kind, entity, "", "Imported from mapped CSV");
        }

        let abs_cents = signed_cents.abs();
        let (p_dr, p_cr, o_dr, o_cr) = if signed_cents > 0 {
            (abs_cents, 0, 0, abs_cents)
        } else {
            (0, abs_cents, abs_cents, 0)
        };

        let ent_opt = if entity.is_empty() {
            None
        } else {
            Some(entity.to_string())
        };
        let cls_opt = if class_name.is_empty() {
            None
        } else {
            Some(class_name.to_string())
        };

        ctx.transactions.push(StagedQbTransaction {
            entry_number: entry_num,
            entry_date: date,
            trns_type: if signed_cents > 0 {
                "DEPOSIT".to_string()
            } else {
                "CHECK".to_string()
            },
            memo: full_memo.clone(),
            lines: vec![
                StagedQbLine {
                    account_code: primary_acc.code,
                    account_name: primary_acc.name,
                    description: full_memo.clone(),
                    entity_name: ent_opt.clone(),
                    class_name: cls_opt.clone(),
                    debit_cents: p_dr,
                    credit_cents: p_cr,
                },
                StagedQbLine {
                    account_code: offset_acc.code,
                    account_name: offset_acc.name,
                    description: full_memo,
                    entity_name: ent_opt,
                    class_name: cls_opt,
                    debit_cents: o_dr,
                    credit_cents: o_cr,
                },
            ],
            total_debit_cents: abs_cents,
            total_credit_cents: abs_cents,
            is_balanced: true,
        });
    }
}

// ============================================================================
// LedgerStorage Methods
// ============================================================================

impl LedgerStorage {
    /// Exports a multi-sheet QBO-formatted OpenXML `.xlsx` workbook encoded in Base64.
    /// Sheets: `Chart of Accounts`, `Customers`, `Vendors`, `Products & Services`,
    /// `Trial Balance`, `General Ledger`.
    pub fn export_qbo_workbook_xlsx(
        &self,
        date_from: Option<&str>,
        date_to: Option<&str>,
    ) -> LedgerResult<String> {
        let start_bound = date_from
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("");
        let end_bound = date_to
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("9999-12-31");

        let accounts = self.list_accounts_with_balances(true, None)?;
        let customers = self.list_customers()?;
        let vendors = self.list_vendors()?;
        let items = self.list_items()?;
        let tb = self.get_trial_balance(end_bound, ReportEngine::Sqlite)?;
        let gl = self.get_general_ledger_report(start_bound, end_bound, ReportEngine::Sqlite)?;

        let mut acc_id_map: HashMap<String, String> = HashMap::with_capacity(accounts.len());
        for a in &accounts {
            acc_id_map.insert(a.account.id.clone(), a.account.name.clone());
        }

        // 1. Chart of Accounts
        let mut coa_rows = vec![vec![
            "Account #".to_string(),
            "Account Name".to_string(),
            "Type".to_string(),
            "Detail Type".to_string(),
            "Description".to_string(),
            "Balance".to_string(),
        ]];
        for a in &accounts {
            let (qbo_type, detail) = map_subtype_to_qbo_detail_type(a.account.account_subtype);
            coa_rows.push(vec![
                a.account.code.clone(),
                a.account.name.clone(),
                qbo_type.to_string(),
                detail.to_string(),
                a.account.description.clone(),
                format!("{:.2}", (a.balance_cents as f64) / 100.0),
            ]);
        }

        // 2. Customers
        let mut cust_rows = vec![vec![
            "Name".to_string(),
            "Company".to_string(),
            "Email".to_string(),
            "Phone".to_string(),
            "Billing Street".to_string(),
            "Terms".to_string(),
            "Credit Limit".to_string(),
        ]];
        for c in &customers {
            cust_rows.push(vec![
                c.name.clone(),
                c.company_name.clone(),
                c.email.clone(),
                c.phone.clone(),
                c.billing_address.clone(),
                c.terms.clone(),
                format!("{:.2}", (c.credit_limit_cents as f64) / 100.0),
            ]);
        }

        // 3. Vendors
        let mut vend_rows = vec![vec![
            "Vendor".to_string(),
            "Company".to_string(),
            "Email".to_string(),
            "Phone".to_string(),
            "Address".to_string(),
            "Terms".to_string(),
            "Tax ID".to_string(),
            "Track 1099".to_string(),
        ]];
        for v in &vendors {
            vend_rows.push(vec![
                v.name.clone(),
                v.company_name.clone(),
                v.email.clone(),
                v.phone.clone(),
                v.address.clone(),
                v.terms.clone(),
                v.tax_id.clone(),
                if v.is_1099_eligible {
                    "Yes".to_string()
                } else {
                    "No".to_string()
                },
            ]);
        }

        // 4. Products & Services
        let mut item_rows = vec![vec![
            "Product/Service Name".to_string(),
            "Type".to_string(),
            "Sales Description".to_string(),
            "Sales Price / Rate".to_string(),
            "Income Account".to_string(),
            "Purchase Cost".to_string(),
            "Expense Account".to_string(),
            "Inventory Asset Account".to_string(),
            "Quantity On Hand".to_string(),
            "Taxable".to_string(),
        ]];
        for it in &items {
            let qbo_itype = match it.item_type.to_uppercase().as_str() {
                "INVENTORY" => "Inventory",
                "NON_INVENTORY" | "PART" => "Non-inventory",
                _ => "Service",
            };
            let inc = it
                .income_account_id
                .as_ref()
                .and_then(|id| acc_id_map.get(id))
                .cloned()
                .unwrap_or_default();
            let exp = it
                .expense_account_id
                .as_ref()
                .and_then(|id| acc_id_map.get(id))
                .cloned()
                .unwrap_or_default();
            let asset = it
                .asset_account_id
                .as_ref()
                .and_then(|id| acc_id_map.get(id))
                .cloned()
                .unwrap_or_default();
            item_rows.push(vec![
                it.name.clone(),
                qbo_itype.to_string(),
                it.description.clone(),
                format!("{:.2}", (it.sales_price_cents as f64) / 100.0),
                inc,
                format!("{:.2}", (it.purchase_cost_cents as f64) / 100.0),
                exp,
                asset,
                it.quantity_on_hand.to_string(),
                if it.is_taxable {
                    "Yes".to_string()
                } else {
                    "No".to_string()
                },
            ]);
        }

        // 5. Trial Balance
        let mut tb_rows = vec![vec![
            "Account #".to_string(),
            "Account Name".to_string(),
            "Account Type".to_string(),
            "Debit".to_string(),
            "Credit".to_string(),
        ]];
        for r in &tb.rows {
            tb_rows.push(vec![
                r.account_code.clone(),
                r.account_name.clone(),
                r.account_type.as_str().to_string(),
                format!("{:.2}", (r.debit_balance_cents as f64) / 100.0),
                format!("{:.2}", (r.credit_balance_cents as f64) / 100.0),
            ]);
        }
        tb_rows.push(vec![
            String::new(),
            "TOTAL".to_string(),
            String::new(),
            format!("{:.2}", (tb.total_debit_cents as f64) / 100.0),
            format!("{:.2}", (tb.total_credit_cents as f64) / 100.0),
        ]);

        // 6. General Ledger
        let mut gl_rows = vec![vec![
            "Date".to_string(),
            "Entry #".to_string(),
            "Account #".to_string(),
            "Account Name".to_string(),
            "Memo".to_string(),
            "Description".to_string(),
            "Debit".to_string(),
            "Credit".to_string(),
            "Running Balance".to_string(),
        ]];
        for section in &gl.sections {
            for line in &section.lines {
                gl_rows.push(vec![
                    iso_to_qb_date(&line.entry_date),
                    line.entry_number.clone(),
                    section.account_code.clone(),
                    section.account_name.clone(),
                    line.memo.clone(),
                    line.line_description.clone(),
                    format!("{:.2}", (line.debit_cents as f64) / 100.0),
                    format!("{:.2}", (line.credit_cents as f64) / 100.0),
                    format!("{:.2}", (line.running_balance_cents as f64) / 100.0),
                ]);
            }
        }

        let xlsx_bytes = build_xlsx_workbook(&[
            ("Chart of Accounts", coa_rows),
            ("Customers", cust_rows),
            ("Vendors", vend_rows),
            ("Products & Services", item_rows),
            ("Trial Balance", tb_rows),
            ("General Ledger", gl_rows),
        ]);

        Ok(BASE64.encode(xlsx_bytes))
    }

    /// Reads all `.csv` files inside a QBO Migration `.zip` pack (COA, Customers, Vendors,
    /// Items, Invoices, Bills, Journal Entries) into one unified `QbImportPreview`.
    pub fn parse_qbo_zip_preview(
        &self,
        file_name: &str,
        zip_bytes: &[u8],
    ) -> LedgerResult<QbImportPreview> {
        let entries = read_zip_entries(zip_bytes).map_err(LedgerError::Validation)?;
        let mut tables = Vec::new();
        for (name, bytes) in entries {
            if !name.to_lowercase().ends_with(".csv") {
                continue;
            }
            let text = String::from_utf8_lossy(&bytes);
            let delim = detect_csv_delimiter(&text);
            let rows = parse_csv_rows(&text, delim);
            if !rows.is_empty() {
                tables.push((name, rows));
            }
        }

        if tables.is_empty() {
            return Err(LedgerError::Validation(
                "No non-empty .csv files found in ZIP archive".to_string(),
            ));
        }

        let mut ctx = StagingContext::from_storage(self)?;
        process_named_tables(&mut ctx, tables);
        Ok(ctx.finalize(file_name, "QBO_ZIP"))
    }

    /// Parses an OpenXML `.xlsx` workbook into one unified `QbImportPreview`.
    pub fn parse_xlsx_preview(
        &self,
        file_name: &str,
        xlsx_bytes: &[u8],
    ) -> LedgerResult<QbImportPreview> {
        let sheets = parse_xlsx_sheets(xlsx_bytes).map_err(LedgerError::Validation)?;
        let mut ctx = StagingContext::from_storage(self)?;
        process_named_tables(&mut ctx, sheets);
        Ok(ctx.finalize(file_name, "XLSX"))
    }

    /// Parses a custom-mapped CSV file into staged balanced `StagedQbTransaction` entries.
    /// Supports either a single signed `amount_col` or separate `debit_col` / `credit_col`.
    pub fn preview_csv_with_mapping(
        &self,
        file_name: &str,
        content: &str,
        mapping: &CsvColumnMapping,
    ) -> LedgerResult<QbImportPreview> {
        let delim_char = if mapping.delimiter.is_empty() {
            detect_csv_delimiter(content)
        } else if mapping.delimiter == "\\t" {
            '\t'
        } else {
            mapping.delimiter.chars().next().unwrap_or(',')
        };
        let rows = parse_csv_rows(content, delim_char);
        let mut ctx = StagingContext::from_storage(self)?;
        stage_mapped_rows(&mut ctx, &rows, mapping);
        Ok(ctx.finalize(file_name, "CSV_MAPPED"))
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::InitCompanyInput;
    use ledger_core::ChartTemplate;

    fn sample_storage() -> LedgerStorage {
        let mut storage = LedgerStorage::open_in_memory().unwrap();
        storage
            .init_company(InitCompanyInput {
                name: "XLSX Test Corp".to_string(),
                legal_name: "XLSX Test Corp LLC".to_string(),
                currency_code: "USD".to_string(),
                fiscal_year_start_month: 1,
                template: ChartTemplate::ServiceBusiness,
                seed_sample_data: true,
            })
            .unwrap();
        storage
    }

    #[test]
    fn test_xlsx_workbook_round_trip() {
        let mut wide_row: Vec<String> = (0..30).map(|i| format!("Col{}", i + 1)).collect();
        wide_row[0] = "Name & <\"Quotes\">".to_string();
        let mut wide_data: Vec<String> = (0..30).map(|i| i.to_string()).collect();
        wide_data[0] = "0042".to_string(); // leading zero must stay text
        wide_data[1] = "1234.56".to_string();
        wide_data[2] = "-78.90".to_string();
        wide_data[3] = "Alpha & Omega".to_string();

        let bytes = build_xlsx_workbook(&[
            ("Summary:Q4/2026", vec![wide_row.clone(), wide_data.clone()]),
            (
                "Notes",
                vec![
                    vec!["Title".to_string(), "Body".to_string()],
                    vec!["Hello".to_string(), "Line1\nLine2".to_string()],
                ],
            ),
        ]);

        let parsed = parse_xlsx_sheets(&bytes).unwrap();
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].0, "Summary Q4 2026");
        assert_eq!(parsed[0].1.len(), 2);
        assert_eq!(parsed[0].1[0][0], "Name & <\"Quotes\">");
        assert_eq!(parsed[0].1[0][29], "Col30");
        assert_eq!(parsed[0].1[1][0], "0042");
        assert_eq!(parsed[0].1[1][1], "1234.56");
        assert_eq!(parsed[0].1[1][2], "-78.90");
        assert_eq!(parsed[0].1[1][3], "Alpha & Omega");
        assert_eq!(parsed[1].0, "Notes");
        assert_eq!(parsed[1].1[1][1], "Line1\nLine2");
    }

    #[test]
    fn test_parse_xlsx_shared_strings_and_booleans() {
        let content_types = "<?xml version=\"1.0\"?><Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"></Types>";
        let workbook = "<?xml version=\"1.0\"?><workbook xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><sheets><sheet name=\"Shared\" sheetId=\"1\" r:id=\"rId1\"/></sheets></workbook>";
        let rels = "<?xml version=\"1.0\"?><Relationships><Relationship Id=\"rId1\" Target=\"worksheets/sheet1.xml\"/></Relationships>";
        let sst = "<?xml version=\"1.0\"?><sst><si><t>Header A</t></si><si><r><t>Hello </t></r><r><t>World</t></r><rPh><t>ignored</t></rPh></si></sst>";
        let sheet = "<?xml version=\"1.0\"?><worksheet><sheetData>\
            <row r=\"1\"><c r=\"A1\" t=\"s\"><v>0</v></c><c r=\"B1\" t=\"str\"><v>FormulaText</v></c><c r=\"C1\" t=\"b\"><v>1</v></c></row>\
            <row r=\"2\"><c r=\"A2\" t=\"s\"><v>1</v></c><c r=\"C2\"><v>42.5</v></c></row>\
            </sheetData></worksheet>";

        let zip = build_zip_archive(&[
            ("[Content_Types].xml", content_types.as_bytes()),
            ("xl/workbook.xml", workbook.as_bytes()),
            ("xl/_rels/workbook.xml.rels", rels.as_bytes()),
            ("xl/sharedStrings.xml", sst.as_bytes()),
            ("xl/worksheets/sheet1.xml", sheet.as_bytes()),
        ]);

        let parsed = parse_xlsx_sheets(&zip).unwrap();
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].0, "Shared");
        assert_eq!(parsed[0].1[0], vec!["Header A", "FormulaText", "TRUE"]);
        assert_eq!(parsed[0].1[1], vec!["Hello World", "", "42.5"]);
    }

    #[test]
    fn test_export_qbo_workbook_xlsx_and_parse_preview() {
        let storage = sample_storage();
        let b64 = storage.export_qbo_workbook_xlsx(None, None).unwrap();
        let xlsx_bytes = BASE64.decode(b64).unwrap();
        assert_eq!(&xlsx_bytes[0..4], &[0x50, 0x4B, 0x03, 0x04]);

        let sheets = parse_xlsx_sheets(&xlsx_bytes).unwrap();
        let sheet_names: Vec<&str> = sheets.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(
            sheet_names,
            vec![
                "Chart of Accounts",
                "Customers",
                "Vendors",
                "Products & Services",
                "Trial Balance",
                "General Ledger",
            ]
        );

        let preview = storage
            .parse_xlsx_preview("qbo_export.xlsx", &xlsx_bytes)
            .unwrap();
        assert_eq!(preview.detected_format, "XLSX");
        assert!(preview.is_balanced);
        assert_eq!(preview.trial_balance_discrepancy_cents, 0);
        assert!(!preview.accounts.is_empty());
        assert!(!preview.transactions.is_empty());
    }

    #[test]
    fn test_export_qbo_migration_pack_zip_and_parse_preview() {
        let storage = sample_storage();
        let zip_b64 = storage.export_qbo_migration_pack_zip().unwrap();
        let zip_bytes = BASE64.decode(zip_b64).unwrap();

        let entries = read_zip_entries(&zip_bytes).unwrap();
        assert!(entries.iter().any(|(n, _)| n == "01_Chart_of_Accounts.csv"));
        assert!(entries.iter().any(|(n, _)| n == "07_Journal_Entries.csv"));

        let preview = storage
            .parse_qbo_zip_preview("migration_pack.zip", &zip_bytes)
            .unwrap();
        assert_eq!(preview.detected_format, "QBO_ZIP");
        assert!(preview.is_balanced);
        assert_eq!(preview.trial_balance_discrepancy_cents, 0);
        assert!(!preview.accounts.is_empty());
        assert!(!preview.transactions.is_empty());
    }

    #[test]
    fn test_inspect_csv_headers_and_preview_with_mapping() {
        let storage = sample_storage();

        // 1. Bank statement CSV with RFC 4180 quotes and semicolon delimiter
        let bank_csv = "Date;Description;Amount;Payee\n\
                        2026-10-10;\"Coffee; bagels\";-18.50;Local Cafe\n\
                        2026-10-11;\"Client, \"\"Acme\"\" retainer\";2500.00;Acme Corp\n";
        let inspection = inspect_csv_headers(bank_csv);
        assert_eq!(inspection.delimiter, ";");
        assert_eq!(inspection.headers, vec!["Date", "Description", "Amount", "Payee"]);
        assert_eq!(inspection.sample_rows.len(), 2);
        assert_eq!(inspection.sample_rows[0][1], "Coffee; bagels");
        assert_eq!(inspection.sample_rows[1][1], "Client, \"Acme\" retainer");
        assert_eq!(inspection.suggested_preset, "Bank Statement");

        let mapped_bank = storage
            .preview_csv_with_mapping("bank.csv", bank_csv, &inspection.suggested_mapping)
            .unwrap();
        assert_eq!(mapped_bank.detected_format, "CSV_MAPPED");
        assert!(mapped_bank.is_balanced);
        assert_eq!(mapped_bank.transactions.len(), 2);
        assert_eq!(mapped_bank.total_debit_cents, 251_850);
        assert_eq!(mapped_bank.total_credit_cents, 251_850);

        // 2. QBO Transaction Detail CSV with separate Debit/Credit columns
        let je_csv = "Journal No,Date,Account Name,Description,Debit,Credit\n\
                      JE-900,10/15/2026,Operating Checking,Wire in,1000.00,0.00\n\
                      JE-900,10/15/2026,Service & Consulting Revenue,Retainer,0.00,1000.00\n";
        let je_insp = inspect_csv_headers(je_csv);
        assert_eq!(je_insp.suggested_preset, "QBO Transaction Detail");

        let mapped_je = storage
            .preview_csv_with_mapping("journal.csv", je_csv, &je_insp.suggested_mapping)
            .unwrap();
        assert!(mapped_je.is_balanced);
        assert_eq!(mapped_je.transactions.len(), 1);
        assert_eq!(mapped_je.transactions[0].lines.len(), 2);
        assert_eq!(mapped_je.total_debit_cents, 100_000);
        assert_eq!(mapped_je.total_credit_cents, 100_000);

        // 3. QBO Chart of Accounts preset detection
        let coa_csv = "Account #,Account Name,Type,Detail Type,Description,Balance\n\
                       1000,Operating Checking,Bank,Checking,Main bank,5000.00\n";
        let coa_insp = inspect_csv_headers(coa_csv);
        assert_eq!(coa_insp.suggested_preset, "QBO Chart of Accounts");
    }

    #[test]
    fn test_read_zip_entries_handles_data_descriptor() {
        // Construct a minimal ZIP entry with bit 3 (data descriptor) set and zeroed local sizes
        let name = b"test.csv";
        let data = b"a,b\n1,2\n";
        let mut crc = Crc::new();
        crc.update(data);
        let crc32 = crc.sum();

        let mut zip = Vec::new();
        // Local file header with flag 0x0008 and zeroed crc/sizes
        zip.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        zip.extend_from_slice(&20u16.to_le_bytes());
        zip.extend_from_slice(&0x0008u16.to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes()); // stored
        zip.extend_from_slice(&0u16.to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes());
        zip.extend_from_slice(&0u32.to_le_bytes()); // crc = 0 in local header
        zip.extend_from_slice(&0u32.to_le_bytes()); // comp = 0 in local header
        zip.extend_from_slice(&0u32.to_le_bytes()); // uncomp = 0 in local header
        zip.extend_from_slice(&(name.len() as u16).to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes());
        zip.extend_from_slice(name);
        zip.extend_from_slice(data);
        // Optional data descriptor
        zip.extend_from_slice(&0x0807_4b50u32.to_le_bytes());
        zip.extend_from_slice(&crc32.to_le_bytes());
        zip.extend_from_slice(&(data.len() as u32).to_le_bytes());
        zip.extend_from_slice(&(data.len() as u32).to_le_bytes());

        let cd_offset = zip.len() as u32;
        zip.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        zip.extend_from_slice(&20u16.to_le_bytes());
        zip.extend_from_slice(&20u16.to_le_bytes());
        zip.extend_from_slice(&0x0008u16.to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes());
        zip.extend_from_slice(&crc32.to_le_bytes());
        zip.extend_from_slice(&(data.len() as u32).to_le_bytes());
        zip.extend_from_slice(&(data.len() as u32).to_le_bytes());
        zip.extend_from_slice(&(name.len() as u16).to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes());
        zip.extend_from_slice(&0u32.to_le_bytes());
        zip.extend_from_slice(&0u32.to_le_bytes()); // local header offset
        zip.extend_from_slice(name);
        let cd_size = (zip.len() as u32) - cd_offset;

        zip.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes());
        zip.extend_from_slice(&1u16.to_le_bytes());
        zip.extend_from_slice(&1u16.to_le_bytes());
        zip.extend_from_slice(&cd_size.to_le_bytes());
        zip.extend_from_slice(&cd_offset.to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes());

        let entries = read_zip_entries(&zip).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].0, "test.csv");
        assert_eq!(entries[0].1, data);
    }
}
