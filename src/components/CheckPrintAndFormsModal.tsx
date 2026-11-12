import React, { useEffect, useState } from "react";
import { Paperclip, Printer, Save, Sliders, Trash2, X } from "lucide-react";
import {
  CheckPrintQueueItem,
  DocumentAttachment,
  FormTemplateConfig,
  formatCents,
} from "../types/ledger";
import { ledgerApi } from "../lib/api";

interface Props {
  isOpen: boolean;
  onClose: () => void;
  initialTab?: "CHECKS" | "TEMPLATES" | "ATTACHMENTS";
  entityType?: string;
  entityId?: string;
}

export const CheckPrintAndFormsModal: React.FC<Props> = ({
  isOpen,
  onClose,
  initialTab = "CHECKS",
  entityType = "COMPANY",
  entityId = "default",
}) => {
  const [tab, setTab] = useState<"CHECKS" | "TEMPLATES" | "ATTACHMENTS">(
    initialTab
  );
  const [queue, setQueue] = useState<CheckPrintQueueItem[]>([]);
  const [selectedIds, setSelectedIds] = useState<string[]>([]);
  const [startingCheckNo, setStartingCheckNo] = useState("1001");
  const [topOffsetMm, setTopOffsetMm] = useState(0);
  const [leftOffsetMm, setLeftOffsetMm] = useState(0);

  const [formType, setFormType] = useState("INVOICE");
  const [tpl, setTpl] = useState<FormTemplateConfig | null>(null);

  const [attachments, setAttachments] = useState<DocumentAttachment[]>([]);
  const [attNotes, setAttNotes] = useState("");
  const [statusMsg, setStatusMsg] = useState<string | null>(null);

  useEffect(() => {
    if (!isOpen) return;
    setTab(initialTab);
    ledgerApi.listCheckPrintQueue().then((q) => {
      setQueue(q);
      setSelectedIds(q.filter((x) => x.status === "QUEUED").map((x) => x.id));
    });
    ledgerApi.getFormTemplate(formType).then(setTpl);
    ledgerApi
      .listDocumentAttachments(entityType, entityId)
      .then(setAttachments);
  }, [isOpen, initialTab, formType, entityType, entityId]);

  if (!isOpen) return null;

  const handlePrintBatch = async () => {
    if (selectedIds.length === 0) return;
    const updated = await ledgerApi.markChecksPrinted({
      ids: selectedIds,
      starting_check_number: parseInt(startingCheckNo, 10) || 1001,
    });
    setQueue(updated);
    setStatusMsg(
      `Printed ${selectedIds.length} check(s) starting at #${startingCheckNo}.`
    );
    window.print();
  };

  const handleSaveTemplate = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!tpl) return;
    const saved = await ledgerApi.saveFormTemplate(tpl);
    setTpl(saved);
    setStatusMsg(`Saved ${saved.form_type} form template.`);
  };

  const handleUploadFile = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    const reader = new FileReader();
    reader.onload = async () => {
      const dataUrl = String(reader.result || "");
      const base64 = dataUrl.includes(",") ? dataUrl.split(",")[1] : dataUrl;
      await ledgerApi.addDocumentAttachment({
        entity_type: entityType,
        entity_id: entityId,
        file_name: file.name,
        mime_type: file.type || "application/octet-stream",
        content_base64: base64,
        notes: attNotes,
      });
      setAttNotes("");
      setAttachments(
        await ledgerApi.listDocumentAttachments(entityType, entityId)
      );
      setStatusMsg(`Attached ${file.name}.`);
    };
    reader.readAsDataURL(file);
  };

  return (
    <div className="fixed inset-0 z-50 bg-black/70 backdrop-blur-sm flex items-center justify-center p-4">
      <div className="w-full max-w-4xl rounded-2xl bg-slate-900 border border-slate-700 shadow-2xl overflow-hidden flex flex-col max-h-[90vh]">
        <div className="px-5 py-3.5 border-b border-slate-800 flex items-center justify-between">
          <div className="flex items-center gap-2">
            {(
              [
                { id: "CHECKS", label: "Check Print Queue", icon: Printer },
                { id: "TEMPLATES", label: "Form Templates", icon: Sliders },
                { id: "ATTACHMENTS", label: "Attachments", icon: Paperclip },
              ] as const
            ).map((t) => {
              const Icon = t.icon;
              return (
                <button
                  key={t.id}
                  type="button"
                  onClick={() => setTab(t.id)}
                  className={`inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-semibold cursor-pointer ${
                    tab === t.id
                      ? "bg-emerald-500 text-slate-950"
                      : "bg-slate-800 text-slate-300 hover:bg-slate-700"
                  }`}
                >
                  <Icon className="w-3.5 h-3.5" />
                  {t.label}
                </button>
              );
            })}
          </div>
          <button
            type="button"
            onClick={onClose}
            className="p-1.5 rounded-lg text-slate-400 hover:text-slate-100 cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="p-5 overflow-y-auto space-y-4">
          {statusMsg && (
            <div className="px-4 py-2 rounded-lg bg-emerald-500/10 border border-emerald-500/30 text-xs text-emerald-300">
              {statusMsg}
            </div>
          )}

          {tab === "CHECKS" && (
            <div className="space-y-4">
              <div className="flex flex-wrap items-center justify-between gap-3 p-3 rounded-xl bg-slate-950 border border-slate-800 text-xs">
                <div className="flex items-center gap-3">
                  <label className="text-slate-400">
                    Starting Check #
                    <input
                      type="number"
                      value={startingCheckNo}
                      onChange={(e) => setStartingCheckNo(e.target.value)}
                      className="ml-2 w-24 px-2 py-1 rounded bg-slate-900 border border-slate-700 text-slate-100 font-mono"
                    />
                  </label>
                  <label className="text-slate-400">
                    Top Offset (mm)
                    <input
                      type="number"
                      value={topOffsetMm}
                      onChange={(e) =>
                        setTopOffsetMm(parseInt(e.target.value, 10) || 0)
                      }
                      className="ml-2 w-16 px-2 py-1 rounded bg-slate-900 border border-slate-700 text-slate-100 font-mono"
                    />
                  </label>
                  <label className="text-slate-400">
                    Left Offset (mm)
                    <input
                      type="number"
                      value={leftOffsetMm}
                      onChange={(e) =>
                        setLeftOffsetMm(parseInt(e.target.value, 10) || 0)
                      }
                      className="ml-2 w-16 px-2 py-1 rounded bg-slate-900 border border-slate-700 text-slate-100 font-mono"
                    />
                  </label>
                </div>
                <button
                  type="button"
                  onClick={handlePrintBatch}
                  disabled={selectedIds.length === 0}
                  className="inline-flex items-center gap-1.5 px-4 py-1.5 rounded-lg bg-emerald-500 text-slate-950 font-bold disabled:opacity-40 cursor-pointer"
                >
                  <Printer className="w-3.5 h-3.5" /> Print Selected (
                  {selectedIds.length})
                </button>
              </div>

              <table className="w-full text-xs">
                <thead className="bg-slate-950 text-slate-400">
                  <tr>
                    <th className="px-3 py-2 text-left">Select</th>
                    <th className="px-3 py-2 text-left">Date</th>
                    <th className="px-3 py-2 text-left">Payee</th>
                    <th className="px-3 py-2 text-left">Memo</th>
                    <th className="px-3 py-2 text-left">Check #</th>
                    <th className="px-3 py-2 text-left">Status</th>
                    <th className="px-3 py-2 text-right">Amount</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-800/70">
                  {queue.map((item) => (
                    <tr key={item.id}>
                      <td className="px-3 py-2">
                        <input
                          type="checkbox"
                          checked={selectedIds.includes(item.id)}
                          onChange={(e) =>
                            setSelectedIds((prev) =>
                              e.target.checked
                                ? [...prev, item.id]
                                : prev.filter((x) => x !== item.id)
                            )
                          }
                        />
                      </td>
                      <td className="px-3 py-2 font-mono text-slate-400">
                        {item.payment_date}
                      </td>
                      <td className="px-3 py-2 text-slate-100 font-medium">
                        {item.payee_name}
                      </td>
                      <td className="px-3 py-2 text-slate-400">{item.memo}</td>
                      <td className="px-3 py-2 font-mono text-emerald-300">
                        {item.check_number || "To Print"}
                      </td>
                      <td className="px-3 py-2">{item.status}</td>
                      <td className="px-3 py-2 text-right font-mono font-semibold text-slate-100">
                        {formatCents(item.amount_cents)}
                      </td>
                    </tr>
                  ))}
                  {queue.length === 0 && (
                    <tr>
                      <td
                        colSpan={7}
                        className="px-4 py-8 text-center text-slate-500"
                      >
                        No checks queued for printing.
                      </td>
                    </tr>
                  )}
                </tbody>
              </table>
            </div>
          )}

          {tab === "TEMPLATES" && tpl && (
            <form onSubmit={handleSaveTemplate} className="space-y-3 text-xs">
              <div className="grid grid-cols-2 gap-3">
                <div>
                  <label className="block text-slate-400 mb-1">Form Type</label>
                  <select
                    value={formType}
                    onChange={(e) => setFormType(e.target.value)}
                    className="w-full px-3 py-1.5 rounded-lg bg-slate-950 border border-slate-800 text-slate-100"
                  >
                    <option value="INVOICE">Invoice</option>
                    <option value="ESTIMATE">Estimate</option>
                    <option value="PURCHASE_ORDER">Purchase Order</option>
                    <option value="PACKING_SLIP">Packing Slip</option>
                  </select>
                </div>
                <div>
                  <label className="block text-slate-400 mb-1">
                    Company Display Name
                  </label>
                  <input
                    type="text"
                    value={tpl.company_display_name}
                    onChange={(e) =>
                      setTpl({ ...tpl, company_display_name: e.target.value })
                    }
                    className="w-full px-3 py-1.5 rounded-lg bg-slate-950 border border-slate-800 text-slate-100"
                  />
                </div>
              </div>
              <div className="grid grid-cols-2 gap-3">
                <div>
                  <label className="block text-slate-400 mb-1">
                    Header Note
                  </label>
                  <input
                    type="text"
                    value={tpl.header_note}
                    onChange={(e) =>
                      setTpl({ ...tpl, header_note: e.target.value })
                    }
                    className="w-full px-3 py-1.5 rounded-lg bg-slate-950 border border-slate-800 text-slate-100"
                  />
                </div>
                <div>
                  <label className="block text-slate-400 mb-1">
                    Footer Note
                  </label>
                  <input
                    type="text"
                    value={tpl.footer_note}
                    onChange={(e) =>
                      setTpl({ ...tpl, footer_note: e.target.value })
                    }
                    className="w-full px-3 py-1.5 rounded-lg bg-slate-950 border border-slate-800 text-slate-100"
                  />
                </div>
              </div>
              <div className="flex flex-wrap gap-6 pt-2">
                <label className="flex items-center gap-2 text-slate-200">
                  <input
                    type="checkbox"
                    checked={tpl.show_class_col}
                    onChange={(e) =>
                      setTpl({ ...tpl, show_class_col: e.target.checked })
                    }
                  />
                  Show Class Column
                </label>
                <label className="flex items-center gap-2 text-slate-200">
                  <input
                    type="checkbox"
                    checked={tpl.show_tax_col}
                    onChange={(e) =>
                      setTpl({ ...tpl, show_tax_col: e.target.checked })
                    }
                  />
                  Show Tax Column
                </label>
                <label className="flex items-center gap-2 text-slate-200">
                  <input
                    type="checkbox"
                    checked={tpl.show_balance_due}
                    onChange={(e) =>
                      setTpl({ ...tpl, show_balance_due: e.target.checked })
                    }
                  />
                  Show Balance Due Stamp
                </label>
              </div>
              <button
                type="submit"
                className="inline-flex items-center gap-1.5 px-4 py-2 rounded-lg bg-emerald-500 text-slate-950 font-bold cursor-pointer"
              >
                <Save className="w-3.5 h-3.5" /> Save Template
              </button>
            </form>
          )}

          {tab === "ATTACHMENTS" && (
            <div className="space-y-3 text-xs">
              <div className="flex flex-wrap items-center gap-3 p-3 rounded-xl bg-slate-950 border border-slate-800">
                <input
                  type="text"
                  value={attNotes}
                  onChange={(e) => setAttNotes(e.target.value)}
                  placeholder="Attachment note (e.g., Signed W-9 / Receipt)"
                  className="flex-1 px-3 py-1.5 rounded-lg bg-slate-900 border border-slate-800 text-slate-100"
                />
                <label className="px-3 py-1.5 rounded-lg bg-emerald-500 text-slate-950 font-bold cursor-pointer">
                  Attach File
                  <input
                    type="file"
                    onChange={handleUploadFile}
                    className="hidden"
                  />
                </label>
              </div>
              <div className="divide-y divide-slate-800 rounded-xl border border-slate-800">
                {attachments.map((a) => (
                  <div
                    key={a.id}
                    className="px-4 py-2.5 flex items-center justify-between"
                  >
                    <div>
                      <div className="font-semibold text-slate-100">
                        {a.file_name}
                      </div>
                      <div className="text-[11px] text-slate-400">
                        {(a.size_bytes / 1024).toFixed(1)} KB · {a.notes || "—"}
                      </div>
                    </div>
                    <button
                      type="button"
                      onClick={async () => {
                        await ledgerApi.deleteDocumentAttachment(a.id);
                        setAttachments(
                          await ledgerApi.listDocumentAttachments(
                            entityType,
                            entityId
                          )
                        );
                      }}
                      className="p-1.5 text-slate-400 hover:text-rose-400 cursor-pointer"
                    >
                      <Trash2 className="w-4 h-4" />
                    </button>
                  </div>
                ))}
                {attachments.length === 0 && (
                  <div className="p-6 text-center text-slate-500">
                    No documents attached yet.
                  </div>
                )}
              </div>
            </div>
          )}
        </div>
      </div>
    </div>
  );
};

