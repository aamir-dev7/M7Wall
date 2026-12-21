import { useMemo, useState } from 'react';
import {
  Check,
  Copy,
  ExternalLink,
  Eye,
  EyeOff,
  Files,
  Pencil,
  Plus,
  Star,
  Trash2,
  X,
} from 'lucide-react';
import {
  CATALOG_KINDS,
  CATALOG_PLATFORMS,
  SCHEMA_LIMITS,
  catalogPlatformLabel,
  formatBytes,
  formatRelativeTime,
  validateCatalogInput,
  type CatalogDoc,
  type CatalogInput,
  type CatalogKind,
  type CatalogPlatform,
} from '../schema';

interface Props {
  items: CatalogDoc[];
  loading: boolean;
  error: string | null;
  onRetry: () => void;
  onSave: (input: CatalogInput, existing?: CatalogDoc | null) => Promise<void>;
  onDelete: (id: string) => Promise<void>;
}

const EMPTY_FORM: CatalogInput = {
  id: '',
  title: '',
  kind: 'video',
  platform: 'windows',
  resolution: '1920x1080',
  size_bytes: 0,
  sha256: '',
  download_url: '',
  thumb_url: '',
  tags: [],
  featured: false,
  enabled: true,
};

const DEVICE_SELECT_OPTIONS: CatalogPlatform[] = [
  'windows',
  'linux',
  'android',
  'desktop',
  'all',
];

type FilterTab = 'everything' | 'windows' | 'linux' | 'android' | 'desktop' | 'all';

interface BulkRow {
  fileName: string;
  id: string;
  title: string;
  kind: CatalogKind;
  platform: CatalogPlatform;
  resolution: string;
  size_bytes: number;
  sha256: string;
  thumb_url: string;
}

function slugifyId(raw: string): string {
  return raw
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-+|-+$/g, '')
    .slice(0, 64);
}

function titleFromFileName(name: string): string {
  const base = name.replace(/\.[^.]+$/, '').replace(/[_-]+/g, ' ').trim();
  const capped = base.slice(0, SCHEMA_LIMITS.MAX_CATALOG_TITLE);
  return capped ? capped.replace(/\b\w/g, (c) => c.toUpperCase()) : 'Wallpaper';
}

function guessKind(fileName: string): CatalogKind {
  const ext = fileName.split('.').pop()?.toLowerCase() ?? '';
  if (ext === 'wgsl' || ext === 'glsl' || ext === 'frag') return 'shader';
  return 'video';
}

async function sha256FileHex(file: File): Promise<string> {
  const buf = await file.arrayBuffer();
  const hash = await crypto.subtle.digest('SHA-256', buf);
  return Array.from(new Uint8Array(hash))
    .map((b) => b.toString(16).padStart(2, '0'))
    .join('');
}

function matchesFilter(item: CatalogDoc, filter: FilterTab): boolean {
  if (filter === 'everything') return true;
  if (filter === 'windows') {
    return item.platform === 'windows' || item.platform === 'desktop' || item.platform === 'all';
  }
  if (filter === 'linux') {
    return item.platform === 'linux' || item.platform === 'desktop' || item.platform === 'all';
  }
  if (filter === 'android') {
    return item.platform === 'android' || item.platform === 'mobile' || item.platform === 'all';
  }
  return item.platform === filter;
}

export function CatalogView({
  items,
  loading,
  error,
  onRetry,
  onSave,
  onDelete,
}: Props) {
  const [filterTab, setFilterTab] = useState<FilterTab>('everything');
  const [editing, setEditing] = useState<CatalogDoc | null>(null);
  const [modalOpen, setModalOpen] = useState(false);
  const [form, setForm] = useState<CatalogInput>(EMPTY_FORM);
  const [tagsText, setTagsText] = useState('');
  const [saving, setSaving] = useState(false);
  const [formError, setFormError] = useState<string | null>(null);

  // Bulk multi-file add state
  const [bulkOpen, setBulkOpen] = useState(false);
  const [bulkTag, setBulkTag] = useState('pack-02');
  const [bulkPlatform, setBulkPlatform] = useState<CatalogPlatform>('windows');
  const [bulkResolution, setBulkResolution] = useState('1920x1080');
  const [bulkTagsText, setBulkTagsText] = useState('');
  const [bulkEnabled, setBulkEnabled] = useState(true);
  const [bulkRows, setBulkRows] = useState<BulkRow[]>([]);
  const [bulkHashing, setBulkHashing] = useState(false);
  const [bulkSaving, setBulkSaving] = useState(false);
  const [bulkError, setBulkError] = useState<string | null>(null);
  const [bulkCopied, setBulkCopied] = useState(false);

  const filteredItems = useMemo(
    () => items.filter((item) => matchesFilter(item, filterTab)),
    [items, filterTab],
  );

  function openAdd() {
    setEditing(null);
    setForm({
      ...EMPTY_FORM,
      platform:
        filterTab === 'windows' || filterTab === 'linux' || filterTab === 'android' || filterTab === 'desktop'
          ? filterTab
          : 'all',
    });
    setTagsText('');
    setFormError(null);
    setModalOpen(true);
  }

  function openBulk() {
    setBulkPlatform(
      filterTab === 'windows' || filterTab === 'linux' || filterTab === 'android' || filterTab === 'desktop'
        ? filterTab
        : 'windows',
    );
    setBulkRows([]);
    setBulkError(null);
    setBulkCopied(false);
    setBulkOpen(true);
  }

  function openEdit(item: CatalogDoc) {
    setEditing(item);
    setForm({
      id: item.id,
      title: item.title,
      kind: item.kind,
      platform: item.platform,
      resolution: item.resolution,
      size_bytes: item.size_bytes,
      sha256: item.sha256,
      download_url: item.download_url,
      thumb_url: item.thumb_url,
      tags: item.tags,
      featured: item.featured,
      enabled: item.enabled,
    });
    setTagsText(item.tags.join(', '));
    setFormError(null);
    setModalOpen(true);
  }

  async function handleSubmit(e: React.FormEvent) {
    e.preventDefault();
    const tags = tagsText
      .split(',')
      .map((t) => t.trim())
      .filter((t) => t.length > 0);
    const payload: CatalogInput = {
      ...form,
      id: editing ? editing.id : form.id.trim() || slugifyId(form.title),
      sha256: form.sha256.trim().toLowerCase(),
      size_bytes: Math.floor(Number(form.size_bytes) || 0),
      tags,
    };
    const invalid = validateCatalogInput(payload);
    if (invalid) {
      setFormError(invalid);
      return;
    }
    setFormError(null);
    setSaving(true);
    try {
      await onSave(payload, editing);
      setModalOpen(false);
    } catch (err) {
      setFormError(err instanceof Error ? err.message : String(err));
    } finally {
      setSaving(false);
    }
  }

  async function handleBulkFilesSelected(fileList: FileList | null) {
    if (!fileList || fileList.length === 0) return;
    setBulkError(null);
    setBulkHashing(true);
    try {
      const files = Array.from(fileList).slice(0, 30);
      const nextRows: BulkRow[] = [];
      for (const file of files) {
        if (file.size <= 0 || file.size > SCHEMA_LIMITS.MAX_CATALOG_BYTES) {
          setBulkError(
            `"${file.name}" skipped (size must be 1 byte – 250 MB).`,
          );
          continue;
        }
        const sha256 = await sha256FileHex(file);
        const title = titleFromFileName(file.name);
        const id = slugifyId(file.name.replace(/\.[^.]+$/, '')) || `wp-${sha256.slice(0, 8)}`;
        nextRows.push({
          fileName: file.name,
          id,
          title,
          kind: guessKind(file.name),
          platform: bulkPlatform,
          resolution: bulkResolution.trim() || 'unknown',
          size_bytes: file.size,
          sha256,
          thumb_url: '',
        });
      }
      setBulkRows((prev) => [...prev, ...nextRows]);
    } catch (err) {
      setBulkError(err instanceof Error ? err.message : String(err));
    } finally {
      setBulkHashing(false);
    }
  }

  function applyPlatformToAllRows(platform: CatalogPlatform) {
    setBulkPlatform(platform);
    setBulkRows((prev) => prev.map((r) => ({ ...r, platform })));
  }

  function buildGhUploadCommand(): string {
    const cleanTag = bulkTag.trim() || 'pack-02';
    const names = bulkRows.map((r) => `"${r.fileName}"`).join(' ');
    return `gh release create ${cleanTag} --repo aamir-dev7/M7Wall-Wallpapers --title "${cleanTag}" ${names}`;
  }

  async function handleBulkSave() {
    const cleanTag = bulkTag.trim();
    if (!cleanTag || /[\s/\\?#]/.test(cleanTag)) {
      setBulkError('Enter a valid Release Tag (e.g. pack-02) with no spaces or slashes.');
      return;
    }
    if (bulkRows.length === 0) {
      setBulkError('Select at least one wallpaper file first.');
      return;
    }
    const tags = bulkTagsText
      .split(',')
      .map((t) => t.trim())
      .filter((t) => t.length > 0)
      .slice(0, SCHEMA_LIMITS.MAX_CATALOG_TAGS);

    const payloads: CatalogInput[] = [];
    for (const row of bulkRows) {
      const payload: CatalogInput = {
        id: row.id.trim() || slugifyId(row.title),
        title: row.title.trim(),
        kind: row.kind,
        platform: row.platform,
        resolution: row.resolution.trim() || 'unknown',
        size_bytes: Math.floor(row.size_bytes),
        sha256: row.sha256.trim().toLowerCase(),
        download_url: `https://github.com/aamir-dev7/M7Wall-Wallpapers/releases/download/${cleanTag}/${encodeURIComponent(row.fileName)}`,
        thumb_url: row.thumb_url.trim(),
        tags,
        featured: false,
        enabled: bulkEnabled,
      };
      const invalid = validateCatalogInput(payload);
      if (invalid) {
        setBulkError(`${row.fileName}: ${invalid}`);
        return;
      }
      payloads.push(payload);
    }

    setBulkError(null);
    setBulkSaving(true);
    try {
      for (const payload of payloads) {
        await onSave(payload, null);
      }
      setBulkOpen(false);
      setBulkRows([]);
    } catch (err) {
      setBulkError(err instanceof Error ? err.message : String(err));
    } finally {
      setBulkSaving(false);
    }
  }

  async function handleToggle(item: CatalogDoc, field: 'enabled' | 'featured') {
    const payload: CatalogInput = {
      id: item.id,
      title: item.title,
      kind: item.kind,
      platform: item.platform,
      resolution: item.resolution,
      size_bytes: item.size_bytes,
      sha256: item.sha256,
      download_url: item.download_url,
      thumb_url: item.thumb_url,
      tags: item.tags,
      featured: field === 'featured' ? !item.featured : item.featured,
      enabled: field === 'enabled' ? !item.enabled : item.enabled,
    };
    await onSave(payload, item);
  }

  const filterTabs: { id: FilterTab; label: string }[] = [
    { id: 'everything', label: 'All Entries' },
    { id: 'windows', label: 'Windows' },
    { id: 'linux', label: 'Linux' },
    { id: 'android', label: 'Android' },
    { id: 'desktop', label: 'Desktop Only' },
    { id: 'all', label: 'Shared (All)' },
  ];

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-base font-semibold text-slate-100">
            Discover Catalog
          </h2>
          <p className="text-xs text-slate-400 mt-0.5">
            Target specific devices (<span className="text-slate-200">Windows</span>,{' '}
            <span className="text-slate-200">Linux</span>,{' '}
            <span className="text-slate-200">Android</span>, or{' '}
            <span className="text-slate-200">All</span>) hosted on{' '}
            <a
              href="https://github.com/aamir-dev7/M7Wall-Wallpapers/releases"
              target="_blank"
              rel="noreferrer"
              className="text-violet-400 hover:text-violet-300 inline-flex items-center gap-1"
            >
              M7Wall-Wallpapers Releases
              <ExternalLink className="w-3 h-3" />
            </a>
            .
          </p>
        </div>

        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={openBulk}
            className="h-9 px-3.5 rounded-lg border border-slate-700 bg-slate-900 text-xs font-medium text-slate-100 hover:bg-slate-800 inline-flex items-center gap-1.5 cursor-pointer"
          >
            <Files className="w-3.5 h-3.5 text-violet-400" />
            Bulk Add Files
          </button>
          <button
            type="button"
            onClick={openAdd}
            className="h-9 px-4 rounded-lg bg-violet-600 text-xs font-medium text-white hover:bg-violet-500 inline-flex items-center gap-1.5 cursor-pointer"
          >
            <Plus className="w-3.5 h-3.5" />
            Add Wallpaper
          </button>
        </div>
      </div>

      {/* Device Filter Pills */}
      <div className="flex flex-wrap items-center gap-1.5">
        {filterTabs.map((tab) => {
          const count = items.filter((item) => matchesFilter(item, tab.id)).length;
          const active = filterTab === tab.id;
          return (
            <button
              key={tab.id}
              type="button"
              onClick={() => setFilterTab(tab.id)}
              className={`h-8 px-3 rounded-lg text-xs font-medium border transition-colors cursor-pointer ${
                active
                  ? 'bg-violet-600/20 border-violet-500/70 text-violet-200'
                  : 'bg-[#10131e] border-slate-800 text-slate-400 hover:text-slate-200'
              }`}
            >
              {tab.label} <span className="ml-1 font-mono text-[10px] opacity-75">{count}</span>
            </button>
          );
        })}
      </div>

      {error && (
        <div className="p-4 rounded-xl border border-rose-800/70 bg-rose-950/30 flex items-center justify-between gap-4">
          <p className="text-xs text-rose-200 font-mono break-words">{error}</p>
          <button
            type="button"
            onClick={onRetry}
            className="px-3 py-1.5 text-xs rounded-lg border border-rose-700 text-rose-100 hover:bg-rose-900/40 shrink-0 cursor-pointer"
          >
            Retry
          </button>
        </div>
      )}

      {loading && items.length === 0 ? (
        <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
          {[0, 1, 2].map((i) => (
            <div
              key={i}
              className="h-56 rounded-xl border border-slate-800 bg-[#10131e] animate-pulse"
            />
          ))}
        </div>
      ) : filteredItems.length === 0 ? (
        <div className="rounded-xl border border-slate-800/80 bg-[#10131e] p-10 text-center space-y-2">
          <p className="text-sm font-medium text-slate-200">
            No wallpapers for this device filter
          </p>
          <p className="text-xs text-slate-500">
            Use Bulk Add Files or Add Wallpaper and pick the target device.
          </p>
        </div>
      ) : (
        <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
          {filteredItems.map((item) => (
            <div
              key={item.id}
              className={`rounded-xl border bg-[#10131e] overflow-hidden flex flex-col ${
                item.enabled ? 'border-slate-800/80' : 'border-slate-800/50 opacity-65'
              }`}
            >
              <div className="aspect-video bg-[#0b0d14] relative flex items-center justify-center overflow-hidden">
                {item.thumb_url ? (
                  <img
                    src={item.thumb_url}
                    alt={item.title}
                    loading="lazy"
                    className="w-full h-full object-cover"
                  />
                ) : (
                  <span className="text-[11px] font-mono uppercase tracking-wider text-slate-600">
                    {item.kind}
                  </span>
                )}
                <div className="absolute top-2 left-2 flex items-center gap-1.5">
                  <span className="px-2 py-0.5 rounded bg-slate-950/80 border border-slate-700/70 text-[10px] font-mono uppercase text-slate-200">
                    {item.kind}
                  </span>
                  <span className="px-2 py-0.5 rounded bg-slate-950/80 border border-violet-500/40 text-[10px] font-medium text-violet-200">
                    {catalogPlatformLabel(item.platform)}
                  </span>
                </div>
                {item.featured && (
                  <span className="absolute top-2 right-2 p-1 rounded bg-amber-500/20 border border-amber-500/40 text-amber-300">
                    <Star className="w-3 h-3 fill-current" />
                  </span>
                )}
              </div>

              <div className="p-4 flex-1 flex flex-col gap-3">
                <div>
                  <h3 className="text-sm font-semibold text-slate-100 truncate">
                    {item.title}
                  </h3>
                  <p className="text-[11px] font-mono text-slate-500 mt-0.5">
                    {item.resolution} · {formatBytes(item.size_bytes)} ·{' '}
                    {formatRelativeTime(item.updated_at)}
                  </p>
                </div>

                {item.tags.length > 0 && (
                  <div className="flex flex-wrap gap-1">
                    {item.tags.slice(0, 4).map((tag) => (
                      <span
                        key={tag}
                        className="px-2 py-0.5 rounded bg-slate-800/70 text-[10px] text-slate-300"
                      >
                        {tag}
                      </span>
                    ))}
                  </div>
                )}

                <div className="mt-auto pt-2 border-t border-slate-800/80 flex items-center justify-between gap-2">
                  <div className="flex items-center gap-1">
                    <button
                      type="button"
                      title={item.enabled ? 'Hide from users' : 'Publish to users'}
                      onClick={() => void handleToggle(item, 'enabled')}
                      className={`h-7 px-2 rounded-md border text-[11px] inline-flex items-center gap-1 cursor-pointer ${
                        item.enabled
                          ? 'border-emerald-800/70 bg-emerald-950/40 text-emerald-300'
                          : 'border-slate-700 bg-slate-900 text-slate-400'
                      }`}
                    >
                      {item.enabled ? <Eye className="w-3 h-3" /> : <EyeOff className="w-3 h-3" />}
                      {item.enabled ? 'Live' : 'Hidden'}
                    </button>
                    <button
                      type="button"
                      title="Toggle featured"
                      onClick={() => void handleToggle(item, 'featured')}
                      className={`h-7 w-7 rounded-md border inline-flex items-center justify-center cursor-pointer ${
                        item.featured
                          ? 'border-amber-700/70 bg-amber-950/40 text-amber-300'
                          : 'border-slate-700 text-slate-400 hover:text-slate-200'
                      }`}
                    >
                      <Star className={`w-3.5 h-3.5 ${item.featured ? 'fill-current' : ''}`} />
                    </button>
                  </div>

                  <div className="flex items-center gap-1">
                    <button
                      type="button"
                      title="Edit"
                      onClick={() => openEdit(item)}
                      className="h-7 w-7 rounded-md border border-slate-700 text-slate-300 hover:bg-slate-800 inline-flex items-center justify-center cursor-pointer"
                    >
                      <Pencil className="w-3.5 h-3.5" />
                    </button>
                    <button
                      type="button"
                      title="Delete"
                      onClick={() => {
                        if (window.confirm(`Delete "${item.title}" from catalog?`)) {
                          void onDelete(item.id);
                        }
                      }}
                      className="h-7 w-7 rounded-md border border-slate-700 text-rose-400 hover:bg-rose-950/50 hover:border-rose-800 inline-flex items-center justify-center cursor-pointer"
                    >
                      <Trash2 className="w-3.5 h-3.5" />
                    </button>
                  </div>
                </div>
              </div>
            </div>
          ))}
        </div>
      )}

      {/* Bulk Multi-File Modal */}
      {bulkOpen && (
        <div className="fixed inset-0 z-50 bg-black/75 flex items-center justify-center p-4">
          <div className="w-full max-w-3xl max-h-[90vh] overflow-y-auto rounded-xl border border-slate-800 bg-[#10131e] p-6 space-y-4">
            <div className="flex items-center justify-between border-b border-slate-800 pb-3">
              <div>
                <h3 className="text-sm font-semibold text-slate-100">
                  Bulk Add Multiple Wallpapers
                </h3>
                <p className="text-[11px] text-slate-400 mt-0.5">
                  Select multiple files — size, SHA-256 hash, title, and download URLs are calculated automatically in your browser.
                </p>
              </div>
              <button
                type="button"
                onClick={() => setBulkOpen(false)}
                className="text-slate-400 hover:text-slate-100 cursor-pointer"
              >
                <X className="w-4 h-4" />
              </button>
            </div>

            <div className="grid grid-cols-1 sm:grid-cols-4 gap-3">
              <div className="space-y-1">
                <label className="text-xs text-slate-400">Target Device</label>
                <select
                  value={bulkPlatform}
                  onChange={(e) => applyPlatformToAllRows(e.target.value as CatalogPlatform)}
                  className="w-full h-9 px-2.5 text-xs bg-[#0b0d14] border border-slate-800 rounded-lg text-slate-100 focus:outline-none focus:border-violet-500"
                >
                  {DEVICE_SELECT_OPTIONS.map((p) => (
                    <option key={p} value={p}>
                      {catalogPlatformLabel(p)}
                    </option>
                  ))}
                </select>
              </div>
              <div className="space-y-1">
                <label className="text-xs text-slate-400">Release Tag</label>
                <input
                  value={bulkTag}
                  onChange={(e) => setBulkTag(e.target.value)}
                  placeholder="pack-02"
                  className="w-full h-9 px-3 text-xs font-mono bg-[#0b0d14] border border-slate-800 rounded-lg text-slate-100 focus:outline-none focus:border-violet-500"
                />
              </div>
              <div className="space-y-1">
                <label className="text-xs text-slate-400">Default Resolution</label>
                <input
                  value={bulkResolution}
                  onChange={(e) => setBulkResolution(e.target.value)}
                  placeholder="1920x1080"
                  className="w-full h-9 px-3 text-xs font-mono bg-[#0b0d14] border border-slate-800 rounded-lg text-slate-100 focus:outline-none focus:border-violet-500"
                />
              </div>
              <div className="space-y-1">
                <label className="text-xs text-slate-400">Tags (optional)</label>
                <input
                  value={bulkTagsText}
                  onChange={(e) => setBulkTagsText(e.target.value)}
                  placeholder="anime, dark"
                  className="w-full h-9 px-3 text-xs bg-[#0b0d14] border border-slate-800 rounded-lg text-slate-100 focus:outline-none focus:border-violet-500"
                />
              </div>
            </div>

            <div className="rounded-lg border border-dashed border-slate-700 bg-[#0b0d14] p-4 flex flex-wrap items-center justify-between gap-3">
              <div className="text-xs text-slate-300">
                <p className="font-medium">Choose multiple `.mp4`, `.webm`, `.mkv`, `.wgsl`, or `.glsl` files</p>
                <p className="text-[11px] text-slate-500 mt-0.5">
                  Files stay local while hashing. Upload them to GitHub Release{' '}
                  <code className="text-violet-300">{bulkTag || 'pack-02'}</code> using the command below.
                </p>
              </div>
              <label className="h-9 px-4 rounded-lg bg-slate-800 hover:bg-slate-700 text-xs font-medium text-white inline-flex items-center cursor-pointer">
                {bulkHashing ? 'Hashing...' : 'Select Files'}
                <input
                  type="file"
                  multiple
                  disabled={bulkHashing}
                  accept=".mp4,.webm,.mkv,.wgsl,.glsl,.frag"
                  className="hidden"
                  onChange={(e) => {
                    void handleBulkFilesSelected(e.target.files);
                    e.target.value = '';
                  }}
                />
              </label>
            </div>

            {bulkRows.length > 0 && (
              <>
                <div className="space-y-2 max-h-64 overflow-y-auto pr-1">
                  {bulkRows.map((row, idx) => (
                    <div
                      key={`${row.fileName}-${idx}`}
                      className="rounded-lg border border-slate-800 bg-[#0b0d14] p-3 grid grid-cols-1 sm:grid-cols-12 gap-2 items-center"
                    >
                      <div className="sm:col-span-3 space-y-1">
                        <input
                          value={row.title}
                          onChange={(e) =>
                            setBulkRows((prev) =>
                              prev.map((r, i) =>
                                i === idx ? { ...r, title: e.target.value, id: slugifyId(e.target.value) || r.id } : r,
                              ),
                            )
                          }
                          className="w-full h-8 px-2 text-xs bg-[#10131e] border border-slate-800 rounded text-slate-100"
                        />
                        <p className="text-[10px] font-mono text-slate-500 truncate">
                          {row.fileName} · {formatBytes(row.size_bytes)}
                        </p>
                      </div>
                      <div className="sm:col-span-2">
                        <select
                          value={row.kind}
                          onChange={(e) =>
                            setBulkRows((prev) =>
                              prev.map((r, i) =>
                                i === idx ? { ...r, kind: e.target.value as CatalogKind } : r,
                              ),
                            )
                          }
                          className="w-full h-8 px-2 text-xs bg-[#10131e] border border-slate-800 rounded text-slate-100"
                        >
                          {CATALOG_KINDS.map((k) => (
                            <option key={k} value={k}>
                              {k}
                            </option>
                          ))}
                        </select>
                      </div>
                      <div className="sm:col-span-3">
                        <select
                          value={row.platform}
                          onChange={(e) =>
                            setBulkRows((prev) =>
                              prev.map((r, i) =>
                                i === idx ? { ...r, platform: e.target.value as CatalogPlatform } : r,
                              ),
                            )
                          }
                          className="w-full h-8 px-2 text-xs bg-[#10131e] border border-slate-800 rounded text-slate-100"
                        >
                          {DEVICE_SELECT_OPTIONS.map((p) => (
                            <option key={p} value={p}>
                              {catalogPlatformLabel(p)}
                            </option>
                          ))}
                        </select>
                      </div>
                      <div className="sm:col-span-3">
                        <input
                          value={row.resolution}
                          onChange={(e) =>
                            setBulkRows((prev) =>
                              prev.map((r, i) =>
                                i === idx ? { ...r, resolution: e.target.value } : r,
                              ),
                            )
                          }
                          placeholder="1920x1080"
                          className="w-full h-8 px-2 text-xs font-mono bg-[#10131e] border border-slate-800 rounded text-slate-100"
                        />
                      </div>
                      <div className="sm:col-span-1 flex justify-end">
                        <button
                          type="button"
                          onClick={() => setBulkRows((prev) => prev.filter((_, i) => i !== idx))}
                          className="h-8 w-8 rounded border border-slate-800 text-rose-400 hover:bg-rose-950/40 inline-flex items-center justify-center cursor-pointer"
                        >
                          <Trash2 className="w-3.5 h-3.5" />
                        </button>
                      </div>
                    </div>
                  ))}
                </div>

                <div className="rounded-lg border border-slate-800 bg-[#0b0d14] p-3 flex items-center justify-between gap-2">
                  <code className="text-[11px] font-mono text-slate-300 truncate">
                    {buildGhUploadCommand()}
                  </code>
                  <button
                    type="button"
                    onClick={() => {
                      void navigator.clipboard.writeText(buildGhUploadCommand());
                      setBulkCopied(true);
                      setTimeout(() => setBulkCopied(false), 1800);
                    }}
                    className="h-7 px-2.5 rounded border border-slate-700 text-[11px] text-slate-200 hover:bg-slate-800 inline-flex items-center gap-1 shrink-0 cursor-pointer"
                  >
                    {bulkCopied ? <Check className="w-3 h-3 text-emerald-400" /> : <Copy className="w-3 h-3" />}
                    {bulkCopied ? 'Copied' : 'Copy CLI'}
                  </button>
                </div>
              </>
            )}

            <label className="inline-flex items-center gap-2 text-xs text-slate-300 cursor-pointer">
              <input
                type="checkbox"
                checked={bulkEnabled}
                onChange={(e) => setBulkEnabled(e.target.checked)}
                className="accent-violet-600"
              />
              Publish immediately (visible only on each wallpaper's selected device)
            </label>

            {bulkError && (
              <p className="text-xs text-rose-400 font-mono break-words">{bulkError}</p>
            )}

            <div className="flex justify-end gap-2 pt-2 border-t border-slate-800">
              <button
                type="button"
                onClick={() => setBulkOpen(false)}
                className="h-9 px-4 rounded-lg border border-slate-700 text-xs text-slate-300 hover:bg-slate-800 cursor-pointer"
              >
                Cancel
              </button>
              <button
                type="button"
                disabled={bulkSaving || bulkHashing || bulkRows.length === 0}
                onClick={() => void handleBulkSave()}
                className="h-9 px-4 rounded-lg bg-violet-600 text-xs font-medium text-white hover:bg-violet-500 disabled:opacity-50 cursor-pointer"
              >
                {bulkSaving ? 'Saving...' : `Publish ${bulkRows.length} Wallpaper${bulkRows.length === 1 ? '' : 's'}`}
              </button>
            </div>
          </div>
        </div>
      )}

      {/* Single Add / Edit Modal */}
      {modalOpen && (
        <div className="fixed inset-0 z-50 bg-black/75 flex items-center justify-center p-4">
          <form
            onSubmit={handleSubmit}
            className="w-full max-w-lg max-h-[90vh] overflow-y-auto rounded-xl border border-slate-800 bg-[#10131e] p-6 space-y-4"
          >
            <div className="flex items-center justify-between border-b border-slate-800 pb-3">
              <h3 className="text-sm font-semibold text-slate-100">
                {editing ? 'Edit Catalog Wallpaper' : 'Add Catalog Wallpaper'}
              </h3>
              <button
                type="button"
                onClick={() => setModalOpen(false)}
                className="text-slate-400 hover:text-slate-100 cursor-pointer"
              >
                <X className="w-4 h-4" />
              </button>
            </div>

            <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
              <div className="space-y-1">
                <label className="text-xs text-slate-400">Title</label>
                <input
                  required
                  maxLength={SCHEMA_LIMITS.MAX_CATALOG_TITLE}
                  value={form.title}
                  onChange={(e) => {
                    const title = e.target.value;
                    setForm((prev) => ({
                      ...prev,
                      title,
                      id: editing ? prev.id : prev.id || slugifyId(title),
                    }));
                  }}
                  placeholder="Cosmic Horizon"
                  className="w-full h-9 px-3 text-xs bg-[#0b0d14] border border-slate-800 rounded-lg text-slate-100 focus:outline-none focus:border-violet-500"
                />
              </div>

              <div className="space-y-1">
                <label className="text-xs text-slate-400">Slug ID</label>
                <input
                  required
                  disabled={Boolean(editing)}
                  maxLength={128}
                  value={form.id}
                  onChange={(e) => setForm({ ...form, id: e.target.value })}
                  placeholder="cosmic-horizon"
                  className="w-full h-9 px-3 text-xs font-mono bg-[#0b0d14] border border-slate-800 rounded-lg text-slate-100 disabled:opacity-50 focus:outline-none focus:border-violet-500"
                />
              </div>
            </div>

            <div className="grid grid-cols-3 gap-3">
              <div className="space-y-1">
                <label className="text-xs text-slate-400">Kind</label>
                <select
                  value={form.kind}
                  onChange={(e) => setForm({ ...form, kind: e.target.value as CatalogKind })}
                  className="w-full h-9 px-2.5 text-xs bg-[#0b0d14] border border-slate-800 rounded-lg text-slate-100 focus:outline-none focus:border-violet-500"
                >
                  {CATALOG_KINDS.map((k) => (
                    <option key={k} value={k}>
                      {k}
                    </option>
                  ))}
                </select>
              </div>
              <div className="space-y-1">
                <label className="text-xs text-slate-400">Target Device</label>
                <select
                  value={form.platform}
                  onChange={(e) =>
                    setForm({ ...form, platform: e.target.value as CatalogPlatform })
                  }
                  className="w-full h-9 px-2.5 text-xs bg-[#0b0d14] border border-slate-800 rounded-lg text-slate-100 focus:outline-none focus:border-violet-500"
                >
                  {CATALOG_PLATFORMS.map((p) => (
                    <option key={p} value={p}>
                      {catalogPlatformLabel(p)}
                    </option>
                  ))}
                </select>
              </div>
              <div className="space-y-1">
                <label className="text-xs text-slate-400">Resolution</label>
                <input
                  value={form.resolution}
                  onChange={(e) => setForm({ ...form, resolution: e.target.value })}
                  placeholder="1920x1080"
                  className="w-full h-9 px-3 text-xs font-mono bg-[#0b0d14] border border-slate-800 rounded-lg text-slate-100 focus:outline-none focus:border-violet-500"
                />
              </div>
            </div>

            <div className="space-y-1">
              <label className="text-xs text-slate-400">
                Download URL (GitHub Releases asset)
              </label>
              <input
                required
                type="url"
                maxLength={SCHEMA_LIMITS.MAX_CATALOG_URL}
                value={form.download_url}
                onChange={(e) => setForm({ ...form, download_url: e.target.value })}
                placeholder="https://github.com/aamir-dev7/M7Wall-Wallpapers/releases/download/pack-01/clip.mp4"
                className="w-full h-9 px-3 text-xs font-mono bg-[#0b0d14] border border-slate-800 rounded-lg text-slate-100 focus:outline-none focus:border-violet-500"
              />
            </div>

            <div className="space-y-1">
              <label className="text-xs text-slate-400">
                Thumbnail URL (optional)
              </label>
              <input
                type="url"
                maxLength={SCHEMA_LIMITS.MAX_CATALOG_URL}
                value={form.thumb_url}
                onChange={(e) => setForm({ ...form, thumb_url: e.target.value })}
                placeholder="https://github.com/aamir-dev7/M7Wall-Wallpapers/releases/download/pack-01/thumb.jpg"
                className="w-full h-9 px-3 text-xs font-mono bg-[#0b0d14] border border-slate-800 rounded-lg text-slate-100 focus:outline-none focus:border-violet-500"
              />
            </div>

            <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
              <div className="space-y-1">
                <label className="text-xs text-slate-400">Size (bytes)</label>
                <input
                  required
                  type="number"
                  min={1}
                  max={SCHEMA_LIMITS.MAX_CATALOG_BYTES}
                  value={form.size_bytes || ''}
                  onChange={(e) =>
                    setForm({ ...form, size_bytes: Number(e.target.value) || 0 })
                  }
                  placeholder="8421000"
                  className="w-full h-9 px-3 text-xs font-mono bg-[#0b0d14] border border-slate-800 rounded-lg text-slate-100 focus:outline-none focus:border-violet-500"
                />
              </div>

              <div className="space-y-1">
                <label className="text-xs text-slate-400">Tags (comma separated)</label>
                <input
                  value={tagsText}
                  onChange={(e) => setTagsText(e.target.value)}
                  placeholder="space, dark, 4k"
                  className="w-full h-9 px-3 text-xs bg-[#0b0d14] border border-slate-800 rounded-lg text-slate-100 focus:outline-none focus:border-violet-500"
                />
              </div>
            </div>

            <div className="space-y-1">
              <label className="text-xs text-slate-400">SHA-256 Digest (64 hex chars)</label>
              <input
                required
                maxLength={64}
                value={form.sha256}
                onChange={(e) => setForm({ ...form, sha256: e.target.value })}
                placeholder="0123456789abcdef..."
                className="w-full h-9 px-3 text-xs font-mono bg-[#0b0d14] border border-slate-800 rounded-lg text-slate-100 focus:outline-none focus:border-violet-500"
              />
            </div>

            <div className="flex items-center gap-5 pt-1 text-xs text-slate-300">
              <label className="inline-flex items-center gap-2 cursor-pointer">
                <input
                  type="checkbox"
                  checked={form.enabled}
                  onChange={(e) => setForm({ ...form, enabled: e.target.checked })}
                  className="accent-violet-600"
                />
                Published (visible in Discover)
              </label>
              <label className="inline-flex items-center gap-2 cursor-pointer">
                <input
                  type="checkbox"
                  checked={form.featured}
                  onChange={(e) => setForm({ ...form, featured: e.target.checked })}
                  className="accent-amber-500"
                />
                Featured
              </label>
            </div>

            {formError && (
              <p className="text-xs text-rose-400 font-mono break-words">{formError}</p>
            )}

            <div className="flex justify-end gap-2 pt-2 border-t border-slate-800">
              <button
                type="button"
                onClick={() => setModalOpen(false)}
                className="h-9 px-4 rounded-lg border border-slate-700 text-xs text-slate-300 hover:bg-slate-800 cursor-pointer"
              >
                Cancel
              </button>
              <button
                type="submit"
                disabled={saving}
                className="h-9 px-4 rounded-lg bg-violet-600 text-xs font-medium text-white hover:bg-violet-500 disabled:opacity-50 cursor-pointer"
              >
                {saving ? 'Saving...' : editing ? 'Save Changes' : 'Publish Wallpaper'}
              </button>
            </div>
          </form>
        </div>
      )}
    </div>
  );
}
