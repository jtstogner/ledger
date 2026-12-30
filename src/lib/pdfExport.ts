import type { PrintableDocPayload } from "../components/PrintableDocumentModal";
import { formatCents } from "../types/ledger";

function asciiSafe(input: string): string {
  return String(input ?? "")
    .replace(/[\u2018\u2019]/g, "'")
    .replace(/[\u201C\u201D]/g, '"')
    .replace(/[\u2013\u2014]/g, "-")
    .replace(/[^\x20-\x7E]/g, " ");
}

function pdfEscape(input: string): string {
  return asciiSafe(input)
    .replace(/\\/g, "\\\\")
    .replace(/\(/g, "\\(")
    .replace(/\)/g, "\\)");
}

function wrapLine(text: string, maxChars: number): string[] {
  const words = asciiSafe(text).split(/\s+/).filter(Boolean);
  if (words.length === 0) return [];
  const out: string[] = [];
  let line = "";
  for (const w of words) {
    if (!line) {
      line = w;
    } else if (line.length + 1 + w.length <= maxChars) {
      line += " " + w;
    } else {
      out.push(line);
      line = w;
    }
  }
  if (line) out.push(line);
  return out;
}

class PdfBuilder {
  private pages: string[] = [];
  private cmds: string[] = [];
  public y = 742;

  constructor() {}

  private ensureSpace(needed = 16) {
    if (this.y - needed < 54) {
      this.newPage();
    }
  }

  newPage() {
    if (this.cmds.length > 0) {
      this.pages.push(this.cmds.join("\n"));
      this.cmds = [];
    }
    this.y = 742;
  }

  text(x: number, y: number, txt: string, size = 10, bold = false) {
    const font = bold ? "/F2" : "/F1";
    this.cmds.push(
      `BT ${font} ${size} Tf 1 0 0 1 ${x.toFixed(1)} ${y.toFixed(1)} Tm (${pdfEscape(txt)}) Tj ET`
    );
  }

  rightText(rightX: number, y: number, txt: string, size = 10, bold = false) {
    const clean = asciiSafe(txt);
    const estWidth = clean.length * size * (bold ? 0.54 : 0.49);
    this.text(Math.max(48, rightX - estWidth), y, clean, size, bold);
  }

  rule(y: number, weight = 0.6, dashed = false) {
    this.cmds.push("q");
    this.cmds.push("0.75 0.78 0.82 RG");
    this.cmds.push(`${weight} w`);
    if (dashed) this.cmds.push("[4 3] 0 d");
    this.cmds.push(`48 ${y.toFixed(1)} m 564 ${y.toFixed(1)} l S`);
    this.cmds.push("Q");
  }

  rect(x: number, y: number, w: number, h: number, stroke = true, fill = false) {
    this.cmds.push("q");
    if (fill) {
      this.cmds.push("0.94 0.96 0.98 rg");
    }
    this.cmds.push("0.75 0.78 0.82 RG 0.6 w");
    this.cmds.push(
      `${x.toFixed(1)} ${y.toFixed(1)} ${w.toFixed(1)} ${h.toFixed(1)} re ${
        fill && stroke ? "B" : fill ? "f" : "S"
      }`
    );
    this.cmds.push("Q");
  }

  addLine(txt: string, size = 10, bold = false, indent = 48) {
    this.ensureSpace(size + 6);
    this.text(indent, this.y, txt, size, bold);
    this.y -= size + 5;
  }

  buildBytes(): Uint8Array {
    if (this.cmds.length > 0) {
      this.pages.push(this.cmds.join("\n"));
      this.cmds = [];
    }
    if (this.pages.length === 0) {
      this.pages.push("");
    }

    // Object numbering:
    // 1 = Catalog, 2 = Pages, 3 = F1 Helvetica, 4 = F2 Helvetica-Bold
    // For each page i (0..N-1): pageObj = 5 + 2*i, contentObj = 6 + 2*i
    const objects: string[] = [];
    const pageCount = this.pages.length;
    const pageIds: number[] = [];
    for (let i = 0; i < pageCount; i++) {
      pageIds.push(5 + i * 2);
    }

    objects.push(`1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n`);
    objects.push(
      `2 0 obj\n<< /Type /Pages /Kids [${pageIds.map((id) => `${id} 0 R`).join(" ")}] /Count ${pageCount} >>\nendobj\n`
    );
    objects.push(
      `3 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n`
    );
    objects.push(
      `4 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold >>\nendobj\n`
    );

    for (let i = 0; i < pageCount; i++) {
      const pageObjId = 5 + i * 2;
      const contentObjId = 6 + i * 2;
      const stream = this.pages[i];
      objects.push(
        `${pageObjId} 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 3 0 R /F2 4 0 R >> >> /Contents ${contentObjId} 0 R >>\nendobj\n`
      );
      objects.push(
        `${contentObjId} 0 obj\n<< /Length ${stream.length} >>\nstream\n${stream}\nendstream\nendobj\n`
      );
    }

    const header = "%PDF-1.4\n";
    let body = header;
    const offsets: number[] = [0];
    for (const obj of objects) {
      offsets.push(body.length);
      body += obj;
    }

    const xrefStart = body.length;
    let xref = `xref\n0 ${objects.length + 1}\n`;
    xref += `0000000000 65535 f \n`;
    for (let i = 1; i <= objects.length; i++) {
      xref += `${String(offsets[i]).padStart(10, "0")} 00000 n \n`;
    }
    const trailer = `trailer\n<< /Size ${objects.length + 1} /Root 1 0 R >>\nstartxref\n${xrefStart}\n%%EOF\n`;
    const full = body + xref + trailer;
    const out = new Uint8Array(full.length);
    for (let i = 0; i < full.length; i++) {
      out[i] = full.charCodeAt(i) & 0xff;
    }
    return out;
  }
}

export function generatePrintableDocPdfBytes(
  doc: PrintableDocPayload,
  companyName: string,
  companyLegalName?: string
): Uint8Array {
  const pdf = new PdfBuilder();
  const titleName = companyLegalName || companyName || "Ledger";

  // Top Header Band
  pdf.text(48, 748, titleName, 16, true);
  if (companyLegalName && companyLegalName !== companyName) {
    pdf.text(48, 734, companyName, 9, false);
  }

  if (doc.kind === "VOUCHER") {
    pdf.rightText(564, 748, doc.docTypeTitle, 18, true);
    pdf.rightText(564, 732, `#${doc.docNumber}`, 11, true);
    pdf.rule(716, 1.0);

    pdf.rect(48, 646, 280, 58, true, true);
    pdf.text(58, 690, doc.partyLabel.toUpperCase(), 8, true);
    pdf.text(58, 676, doc.partyName, 11, true);
    if (doc.partyAddress) {
      const addrLines = wrapLine(doc.partyAddress, 44).slice(0, 2);
      addrLines.forEach((al, i) => pdf.text(58, 662 - i * 11, al, 9, false));
    }

    pdf.text(360, 690, "Date:", 9, true);
    pdf.rightText(564, 690, doc.docDate, 9, false);
    if (doc.dueOrExpDate) {
      pdf.text(360, 676, `${doc.dueOrExpLabel ?? "Due Date"}:`, 9, true);
      pdf.rightText(564, 676, doc.dueOrExpDate, 9, false);
    }
    if (doc.termsOrMethod) {
      pdf.text(360, 662, `${doc.termsOrMethodLabel ?? "Terms"}:`, 9, true);
      pdf.rightText(564, 662, doc.termsOrMethod, 9, false);
    }
    if (doc.statusBadge) {
      pdf.text(360, 648, "Status:", 9, true);
      pdf.rightText(564, 648, doc.statusBadge, 9, true);
    }

    pdf.y = 620;
    pdf.rect(48, pdf.y - 4, 516, 20, true, true);
    pdf.text(56, pdf.y + 3, "ITEM / DESCRIPTION", 8, true);
    pdf.rightText(370, pdf.y + 3, "QTY", 8, true);
    pdf.rightText(455, pdf.y + 3, "RATE", 8, true);
    pdf.rightText(556, pdf.y + 3, "AMOUNT", 8, true);
    pdf.y -= 22;

    for (const line of doc.lines) {
      if (pdf.y < 140) {
        pdf.newPage();
      }
      const desc = line.item
        ? `${line.item}${line.description ? " - " + line.description : ""}`
        : line.description;
      const wrapped = wrapLine(desc, 52);
      pdf.text(56, pdf.y, wrapped[0] || "", 9, false);
      pdf.rightText(370, pdf.y, line.qty ?? "1", 9, false);
      pdf.rightText(
        455,
        pdf.y,
        line.rateCents !== undefined ? formatCents(line.rateCents) : "-",
        9,
        false
      );
      pdf.rightText(556, pdf.y, formatCents(line.amountCents), 9, true);
      pdf.y -= 14;
      for (const extra of wrapped.slice(1)) {
        pdf.text(64, pdf.y, extra, 8.5, false);
        pdf.y -= 12;
      }
      pdf.rule(pdf.y + 4, 0.3);
      pdf.y -= 4;
    }

    pdf.y -= 8;
    pdf.text(360, pdf.y, "Subtotal:", 10, false);
    pdf.rightText(556, pdf.y, formatCents(doc.subtotalCents), 10, false);
    pdf.y -= 15;
    if (doc.taxCents && doc.taxCents > 0) {
      pdf.text(360, pdf.y, "Tax:", 10, false);
      pdf.rightText(556, pdf.y, formatCents(doc.taxCents), 10, false);
      pdf.y -= 15;
    }
    pdf.text(360, pdf.y, "Total:", 11, true);
    pdf.rightText(556, pdf.y, formatCents(doc.totalCents), 11, true);
    pdf.y -= 16;
    if (doc.balanceDueCents !== undefined) {
      pdf.text(360, pdf.y, "Balance Due:", 11, true);
      pdf.rightText(556, pdf.y, formatCents(doc.balanceDueCents), 11, true);
      pdf.y -= 18;
    }
    if (doc.memo) {
      pdf.addLine(`Memo: ${doc.memo}`, 9, false);
    }
    if (doc.customerMessage) {
      pdf.addLine(doc.customerMessage, 9, false);
    }
  } else if (doc.kind === "CHECK") {
    pdf.rightText(564, 748, `CHECK #${doc.checkNumber}`, 14, true);
    pdf.text(48, 720, `Drawn on: ${doc.bankAccountName}`, 9, false);
    pdf.rightText(564, 720, `Date: ${doc.checkDate}`, 10, true);
    pdf.rect(48, 536, 516, 174, true, false);
    pdf.text(60, 684, "PAY TO THE ORDER OF:", 8, true);
    pdf.text(170, 684, doc.payeeName, 12, true);
    pdf.rightText(552, 684, formatCents(doc.amountCents), 12, true);
    if (doc.payeeAddress) {
      pdf.text(60, 650, doc.payeeAddress, 9, false);
    }
    pdf.text(60, 566, `MEMO: ${doc.memo || "-"}`, 9, false);
    pdf.rightText(552, 566, "AUTHORIZED SIGNATURE: _______________________", 9, false);

    pdf.rule(512, 0.7, true);
    pdf.text(48, 492, "REMITTANCE VOUCHER STUB", 10, true);
    pdf.y = 472;
    for (const st of doc.stubLines) {
      pdf.text(56, pdf.y, st.refNumber, 9, true);
      pdf.text(160, pdf.y, st.description, 9, false);
      pdf.rightText(556, pdf.y, formatCents(st.amountCents), 9, true);
      pdf.y -= 15;
    }
    pdf.rule(pdf.y, 0.7);
    pdf.y -= 16;
    pdf.text(360, pdf.y, "Total Check Amount:", 10, true);
    pdf.rightText(556, pdf.y, formatCents(doc.amountCents), 10, true);
  } else if (doc.kind === "STATEMENT") {
    pdf.rightText(564, 748, "CUSTOMER STATEMENT", 16, true);
    pdf.rightText(564, 732, `As of ${doc.statementDate}`, 10, false);
    pdf.rule(716, 1.0);
    pdf.text(48, 694, doc.customerName, 12, true);
    if (doc.customerAddress) pdf.text(48, 680, doc.customerAddress, 9, false);
    pdf.rightText(
      564,
      694,
      `Total Balance Due: ${formatCents(doc.totalBalanceDueCents)}`,
      12,
      true
    );

    pdf.y = 650;
    pdf.rect(48, pdf.y - 4, 516, 20, true, true);
    pdf.text(54, pdf.y + 3, "DATE", 8, true);
    pdf.text(124, pdf.y + 3, "DOCUMENT", 8, true);
    pdf.text(215, pdf.y + 3, "DESCRIPTION", 8, true);
    pdf.rightText(435, pdf.y + 3, "CHARGE", 8, true);
    pdf.rightText(500, pdf.y + 3, "CREDIT", 8, true);
    pdf.rightText(558, pdf.y + 3, "BALANCE", 8, true);
    pdf.y -= 20;

    for (const r of doc.rows) {
      if (pdf.y < 70) pdf.newPage();
      pdf.text(54, pdf.y, r.date, 8.5, false);
      pdf.text(124, pdf.y, `${r.docType} ${r.docNumber}`, 8.5, true);
      pdf.text(215, pdf.y, r.description.slice(0, 30), 8.5, false);
      pdf.rightText(435, pdf.y, formatCents(r.chargeCents), 8.5, false);
      pdf.rightText(500, pdf.y, formatCents(r.creditCents), 8.5, false);
      pdf.rightText(558, pdf.y, formatCents(r.balanceDueCents), 8.5, true);
      pdf.y -= 15;
    }
  } else if (doc.kind === "TAX_1099") {
    pdf.rightText(564, 748, `FORM 1099-NEC (${doc.taxYear})`, 16, true);
    pdf.rule(716, 1.0);
    pdf.y = 690;
    pdf.addLine(`Payer: ${titleName}`, 11, true);
    pdf.addLine(`Recipient: ${doc.vendorName}`, 11, true);
    if (doc.vendorCompany) pdf.addLine(`Company: ${doc.vendorCompany}`, 10, false);
    pdf.addLine(`Recipient TIN: ${doc.vendorTin || "MISSING"}`, 10, false);
    pdf.addLine(`Address: ${doc.vendorAddress || "MISSING"}`, 10, false);
    pdf.y -= 12;
    pdf.rect(48, pdf.y - 20, 516, 44, true, true);
    pdf.text(60, pdf.y + 4, "Box 1 - Nonemployee Compensation:", 11, true);
    pdf.rightText(552, pdf.y + 4, formatCents(doc.nonemployeeCompCents), 13, true);
  } else if (doc.kind === "TAX_941") {
    pdf.rightText(564, 748, `IRS FORM 941 (Q${doc.quarter} ${doc.year})`, 15, true);
    pdf.rule(716, 1.0);
    pdf.y = 684;
    pdf.addLine(`Paychecks Included: ${doc.paycheckCount}`, 10, false);
    pdf.addLine(`Line 2 - Total Wages & Compensation: ${formatCents(doc.totalWagesCents)}`, 10, true);
    pdf.addLine(`Line 3 - Federal Income Tax Withheld: ${formatCents(doc.fedTaxWithheldCents)}`, 10, false);
    pdf.addLine(`Line 5a - Social Security Tax: ${formatCents(doc.ssTaxCents)}`, 10, false);
    pdf.addLine(`Line 5c - Medicare Tax: ${formatCents(doc.medicareTaxCents)}`, 10, false);
    pdf.addLine(`Line 6 - Total Taxes: ${formatCents(doc.totalTaxesCents)}`, 12, true);
  } else if (doc.kind === "TAX_940") {
    pdf.rightText(564, 748, `IRS FORM 940 (${doc.year})`, 15, true);
    pdf.rule(716, 1.0);
    pdf.y = 684;
    pdf.addLine(`Employees Covered: ${doc.employeeCount}`, 10, false);
    pdf.addLine(`Line 3 - Total Payments to All Employees: ${formatCents(doc.totalPaymentsCents)}`, 10, true);
    pdf.addLine(`Line 4 - Exempt Payments: ${formatCents(doc.exemptPaymentsCents)}`, 10, false);
    pdf.addLine(`Line 5 - Payments in Excess of $7,000: ${formatCents(doc.excessPaymentsCents)}`, 10, false);
    pdf.addLine(`Line 7 - Taxable FUTA Wages: ${formatCents(doc.taxableFutaWagesCents)}`, 10, true);
    pdf.addLine(`Line 8 - FUTA Tax (${doc.ratePct.toFixed(2)}%): ${formatCents(doc.futaTaxCents)}`, 12, true);
  } else if (doc.kind === "TAX_W2") {
    pdf.rightText(564, 748, `FORM W-2 (${doc.year})`, 16, true);
    pdf.rule(716, 1.0);
    pdf.y = 684;
    pdf.addLine(`Employee: ${doc.employeeName}`, 12, true);
    pdf.addLine(`Box 1 - Wages, tips, other comp: ${formatCents(doc.box1WagesCents)}`, 10, true);
    pdf.addLine(`Box 2 - Federal income tax withheld: ${formatCents(doc.box2FedTaxCents)}`, 10, false);
    pdf.addLine(`Box 4 - Social security tax withheld: ${formatCents(doc.box4SsTaxCents)}`, 10, false);
    pdf.addLine(`Box 6 - Medicare tax withheld: ${formatCents(doc.box6MedicareTaxCents)}`, 10, false);
    pdf.addLine(`Box 17 - State income tax: ${formatCents(doc.box17StateTaxCents)}`, 10, false);
  } else if (doc.kind === "PAY_STUB") {
    const s = doc.stub;
    pdf.rightText(564, 748, "EMPLOYEE PAY STUB", 16, true);
    pdf.rightText(564, 732, `Check #${s.check_number || s.id.slice(0, 8)}`, 10, true);
    pdf.rule(716, 1.0);

    pdf.rect(48, 650, 516, 56, true, true);
    pdf.text(58, 690, "EMPLOYEE", 8, true);
    pdf.text(58, 676, s.employee_name, 12, true);
    pdf.text(58, 662, `${s.role_title || "Employee"}  |  Filing: ${s.filing_status}`, 9, false);
    pdf.rightText(554, 690, `Pay Date: ${s.pay_date}`, 9, true);
    pdf.rightText(554, 676, `Period: ${s.period_start} to ${s.period_end}`, 9, false);
    pdf.rightText(554, 662, `Tax Year: ${s.pay_year}`, 9, false);

    pdf.y = 632;
    const drawSectionHeader = (label: string) => {
      if (pdf.y < 120) pdf.newPage();
      pdf.rect(48, pdf.y - 4, 516, 18, true, true);
      pdf.text(56, pdf.y + 2, label, 8.5, true);
      pdf.rightText(435, pdf.y + 2, "CURRENT", 8.5, true);
      pdf.rightText(554, pdf.y + 2, "YTD", 8.5, true);
      pdf.y -= 18;
    };
    const drawRow = (label: string, currentCents: number, ytdCents: number | null, bold = false) => {
      if (pdf.y < 80) pdf.newPage();
      pdf.text(56, pdf.y, label, 9, bold);
      pdf.rightText(435, pdf.y, formatCents(currentCents), 9, bold);
      pdf.rightText(554, pdf.y, ytdCents === null ? "-" : formatCents(ytdCents), 9, bold);
      pdf.y -= 14;
    };

    drawSectionHeader("EARNINGS");
    drawRow("Gross Pay", s.gross_pay_cents, s.ytd_gross_cents, true);
    pdf.y -= 6;

    drawSectionHeader("TAXES WITHHELD");
    drawRow("Federal Income Tax", s.federal_withholding_cents, s.ytd_federal_withholding_cents);
    drawRow("State Income Tax", s.state_withholding_cents, s.ytd_state_withholding_cents);
    drawRow("Social Security", s.social_security_cents, s.ytd_social_security_cents);
    drawRow("Medicare", s.medicare_cents, s.ytd_medicare_cents);
    if (s.additional_medicare_cents > 0) {
      drawRow("Additional Medicare", s.additional_medicare_cents, null);
    }
    pdf.y -= 6;

    drawSectionHeader("BENEFITS, DEDUCTIONS & EMPLOYER MATCH");
    drawRow("Pre-Tax Deductions (Total)", s.pre_tax_deductions_cents, s.ytd_pre_tax_deductions_cents);
    drawRow("Post-Tax Deductions (Total)", s.post_tax_deductions_cents, s.ytd_post_tax_deductions_cents);
    drawRow("Employer 401(k) Match", s.employer_match_cents, s.ytd_employer_match_cents);
    for (const b of s.benefit_lines) {
      const matchNote =
        b.employer_match_cents > 0
          ? ` | Match: ${formatCents(b.employer_match_cents)}`
          : "";
      drawRow(
        `  - ${b.name} (${b.is_pre_tax ? "Pre-Tax" : "Post-Tax"}${matchNote})`,
        b.employee_amount_cents,
        null
      );
    }
    pdf.y -= 8;

    pdf.rect(48, pdf.y - 24, 516, 36, true, true);
    pdf.text(60, pdf.y - 4, "NET PAY", 12, true);
    pdf.rightText(435, pdf.y - 4, formatCents(s.net_pay_cents), 13, true);
    pdf.rightText(554, pdf.y - 4, `YTD: ${formatCents(s.ytd_net_pay_cents)}`, 10, true);
    pdf.y -= 40;

    pdf.addLine(
      `PTO Summary - Accrued: ${s.pto_accrued_hours.toFixed(2)} hrs  |  Used: ${s.pto_used_hours.toFixed(2)} hrs  |  Balance: ${s.pto_balance_after_hours.toFixed(2)} hrs`,
      9,
      false
    );
    pdf.addLine(`Employer Total Payroll Taxes (Current): ${formatCents(s.total_employer_tax_cents)}`, 8.5, false);
  }

  return pdf.buildBytes();
}

export function getSuggestedPdfFilename(doc: PrintableDocPayload): string {
  switch (doc.kind) {
    case "VOUCHER":
      return `${doc.docTypeTitle.toLowerCase().replace(/\s+/g, "_")}_${doc.docNumber}.pdf`;
    case "CHECK":
      return `check_${doc.checkNumber}.pdf`;
    case "STATEMENT":
      return `statement_${doc.customerName.replace(/[^a-z0-9]/gi, "_")}_${doc.statementDate}.pdf`;
    case "TAX_1099":
      return `1099_NEC_${doc.taxYear}_${doc.vendorName.replace(/[^a-z0-9]/gi, "_")}.pdf`;
    case "TAX_941":
      return `form_941_${doc.year}_Q${doc.quarter}.pdf`;
    case "TAX_940":
      return `form_940_${doc.year}.pdf`;
    case "TAX_W2":
      return `form_W2_${doc.year}_${doc.employeeName.replace(/[^a-z0-9]/gi, "_")}.pdf`;
    case "PAY_STUB":
      return `pay_stub_${doc.stub.employee_name.replace(/[^a-z0-9]/gi, "_")}_${doc.stub.pay_date}.pdf`;
  }
}

export function downloadBytesFile(
  filename: string,
  bytes: Uint8Array,
  mimeType: string
) {
  const copy = new Uint8Array(bytes.byteLength);
  copy.set(bytes);
  const blob = new Blob([copy], { type: mimeType });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = filename;
  document.body.appendChild(a);
  a.click();
  document.body.removeChild(a);
  URL.revokeObjectURL(url);
}

export function downloadBase64File(
  filename: string,
  base64Data: string,
  mimeType: string
) {
  const clean = base64Data.includes(",") ? base64Data.split(",")[1] : base64Data;
  const bin = atob(clean);
  const bytes = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) {
    bytes[i] = bin.charCodeAt(i);
  }
  downloadBytesFile(filename, bytes, mimeType);
}

export function downloadPrintableDocPdf(
  doc: PrintableDocPayload,
  companyName: string,
  companyLegalName?: string
) {
  const bytes = generatePrintableDocPdfBytes(doc, companyName, companyLegalName);
  downloadBytesFile(getSuggestedPdfFilename(doc), bytes, "application/pdf");
}

function uint8ToWrappedBase64(bytes: Uint8Array): string {
  let bin = "";
  for (let i = 0; i < bytes.length; i++) {
    bin += String.fromCharCode(bytes[i]);
  }
  const b64 = btoa(bin);
  const lines: string[] = [];
  for (let i = 0; i < b64.length; i += 76) {
    lines.push(b64.slice(i, i + 76));
  }
  return lines.join("\r\n");
}

export function downloadEmlWithPdfAttachment(opts: {
  fromName: string;
  fromEmail: string;
  toEmail: string;
  subject: string;
  body: string;
  pdfFilename: string;
  pdfBytes: Uint8Array;
}) {
  const boundary = `----=_LedgerBoundary_${Date.now()}`;
  const b64Pdf = uint8ToWrappedBase64(opts.pdfBytes);
  const safeFrom = `${asciiSafe(opts.fromName || "Billing")} <${opts.fromEmail || "billing@company.local"}>`;
  const eml = [
    `From: ${safeFrom}`,
    `To: ${opts.toEmail}`,
    `Subject: ${asciiSafe(opts.subject)}`,
    `MIME-Version: 1.0`,
    `X-Unsent: 1`,
    `Content-Type: multipart/mixed; boundary="${boundary}"`,
    ``,
    `--${boundary}`,
    `Content-Type: text/plain; charset="utf-8"`,
    `Content-Transfer-Encoding: 7bit`,
    ``,
    opts.body.replace(/\r?\n/g, "\r\n"),
    ``,
    `--${boundary}`,
    `Content-Type: application/pdf; name="${opts.pdfFilename}"`,
    `Content-Disposition: attachment; filename="${opts.pdfFilename}"`,
    `Content-Transfer-Encoding: base64`,
    ``,
    b64Pdf,
    ``,
    `--${boundary}--`,
    ``,
  ].join("\r\n");

  const encoded = new TextEncoder().encode(eml);
  const emlFilename = opts.pdfFilename.replace(/\.pdf$/i, "") + ".eml";
  downloadBytesFile(emlFilename, encoded, "message/rfc822");
}
