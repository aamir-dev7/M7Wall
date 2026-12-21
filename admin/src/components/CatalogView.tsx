import { useMemo, useRef, useState } from 'react';
import {
  Check,
  Copy,
  ExternalLink,
  Eye,
  EyeOff,
  Film,
  Monitor,
  Pencil,
  Smartphone,
  Sparkles,
  Star,
  Terminal,
  Trash2,
  UploadCloud,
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

type FilterTab = 'everything' | 'windows' | 'linux' | 'android' | 'desktop' | 'all';
type KindChoice = 'auto' | CatalogKind;

interface QueuedFile {
  fileName: string;
  id: string;
  title: string;
  kind: CatalogKind;
  platform: CatalogPlatform;
  resolution: string;
  size_bytes: number;
  sha256: string;
}

const DEVICE_PILLS: { id: CatalogPlatform; label: string; short: string }[] = [
  { id: 'windows', label: 'Windows', short: 'Win' },
  { id: 'linux', label: 'Linux', short: 'Linux' },
  { id: 'android', label: 'Android', short: 'Android' },
  { id: 'desktop', label: 'Desktop', short: 'PC' },
  { id: 'all', label: 'All Devices', short: 'All' },
];

const KIND_PILLS: { id: KindChoice; label: string }[] = [
  { id: 'auto', label: 'Auto' },
  { id: 'video', label: 'Video' },
  { id: 'shader', label: 'Shader' },
];

const TAG_STORAGE_KEY = 'm7wall_catalog_tag';

function getSavedTag(): string {
  try {
    return window.localStorage.getItem(TAG_STORAGE_KEY) || 'pack-02';
  } catch {
    return 'pack-02';
  }
}

function saveTag(tag: string) {
  try {
    window.localStorage.setItem(TAG_STORAGE_KEY, tag);
  } catch {
    // ignore storage errors
  }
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

function detectKindFromName(fileName: string): CatalogKind {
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

function detectVideoResolution(file: File): Promise<string> {
  return new Promise((resolve) => {
    const url = URL.createObjectURL(file);
    const video = document.createElement('video');
    let settled = false;
    const finish = (value: string) => {
      if (settled) return;
      settled = true;
      URL.revokeObjectURL(url);
      video.removeAttribute('src');
      video.load();
      resolve(value);
    };
    const timer = window.setTimeout(() => finish('unknown'), 3500);
    video.preload = 'metadata';
    video.muted = true;
    video.onloadedmetadata = () => {
      window.clearTimeout(timer);
      const w = video.videoWidth;
      const h = video.videoHeight;
      if (w > 0 && h > 0 && w <= 99999 && h <= 99999) {
        finish(`${w}x${h}`);
      } else {
        finish('unknown');
      }
    };
    video.onerror = () => {
      window.clearTimeout(timer);
      finish('unknown');
    };
    video.src = url;
  });
}

async function detectResolution(file: File, kind: CatalogKind): Promise<string> {
  if (kind === 'shader') return '3840x2160';
  return detectVideoResolution(file);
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
  const fileInputRef = useRef<HTMLInputElement | null>(null);

  // Direct publish composer state
  const [targetPlatform, setTargetPlatform] = useState<CatalogPlatform>('windows');
  const [kindChoice, setKindChoice] = useState<KindChoice>('auto');
  const [optionalTitle, setOptionalTitle] = useState('');
  const [releaseTag, setReleaseTag] = useState<string>(getSavedTag);
  const [queue, setQueue] = useState<QueuedFile[]>([]);
  const [dragging, setDragging] = useState(false);
  const [processing, setProcessing] = useState(false);
  const [publishing, setPublishing] = useState(false);
  const [composerError, setComposerError] = useState<string | null>(null);
  const [composerSuccess, setComposerSuccess] = useState<string | null>(null);
  const [copiedCli, setCopiedCli] = useState(false);

  // Grid filter + compact edit modal
  const [filterTab, setFilterTab] = useState<FilterTab>('everything');
  const [editing, setEditing] = useState<CatalogDoc | null>(null);
  const [editForm, setEditForm] = useState<CatalogInput | null>(null);
  const [editSaving, setEditSaving] = useState(false);
  const [editError, setEditError] = useState<string | null>(null);

  const filteredItems = useMemo(
    () => items.filter((item) => matchesFilter(item, filterTab)),
    [items, filterTab],
  );

  async function ingestFiles(fileList: FileList | File[] | null) {
    if (!fileList) return;
    const files = Array.from(fileList).slice(0, 30);
    if (files.length === 0) return;

    setComposerError(null);
    setComposerSuccess(null);
    setProcessing(true);

    try {
      const added: QueuedFile[] = [];
      for (const file of files) {
        if (file.size <= 0 || file.size > SCHEMA_LIMITS.MAX_CATALOG_BYTES) {
          setComposerError(`"${file.name}" skipped (must be 1 B – 250 MB).`);
          continue;
        }
        const detectedKind =
          kindChoice === 'auto' ? detectKindFromName(file.name) : kindChoice;
        const [sha256, resolution] = await Promise.all([
          sha256FileHex(file),
          detectResolution(file, detectedKind),
        ]);
        const baseTitle = titleFromFileName(file.name);
        const title =
          files.length === 1 && optionalTitle.trim()
            ? optionalTitle.trim().slice(0, SCHEMA_LIMITS.MAX_CATALOG_TITLE)
            : baseTitle;
        const id =
          slugifyId(title) ||
          slugifyId(file.name.replace(/\.[^.]+$/, '')) ||
          `wp-${sha256.slice(0, 8)}`;

        added.push({
          fileName: file.name,
          id,
          title,
          kind: detectedKind,
          platform: targetPlatform,
          resolution,
          size_bytes: file.size,
          sha256,
        });
      }
      setQueue((prev) => [...prev, ...added]);
    } catch (err) {
      setComposerError(err instanceof Error ? err.message : String(err));
    } finally {
      setProcessing(false);
    }
  }

  function selectPlatform(platform: CatalogPlatform) {
    setTargetPlatform(platform);
    setQueue((prev) => prev.map((q) => ({ ...q, platform })));
  }

  function selectKind(choice: KindChoice) {
    setKindChoice(choice);
    if (choice !== 'auto') {
      setQueue((prev) =>
        prev.map((q) => ({
          ...q,
          kind: choice,
          resolution: choice === 'shader' && q.resolution === 'unknown' ? '3840x2160' : q.resolution,
        })),
      );
    }
  }

  function buildUploadCli(): string {
    const tag = releaseTag.trim() || 'pack-02';
    const files = queue.map((q) => `"${q.fileName}"`).join(' ');
    return `gh release create ${tag} --repo aamir-dev7/M7Wall-Wallpapers --title "${tag}" ${files}`;
  }

  async function handlePublishQueue() {
    const cleanTag = releaseTag.trim() || 'pack-02';
    if (/[\s/\\?#]/.test(cleanTag)) {
      setComposerError('Release tag cannot contain spaces or slashes.');
      return;
    }
    if (queue.length === 0) return;

    saveTag(cleanTag);
    const payloads: CatalogInput[] = [];
    for (let i = 0; i < queue.length; i += 1) {
      const q = queue[i];
      const finalTitle =
        queue.length === 1 && optionalTitle.trim()
          ? optionalTitle.trim().slice(0, SCHEMA_LIMITS.MAX_CATALOG_TITLE)
          : q.title;
      const payload: CatalogInput = {
        id: queue.length === 1 && optionalTitle.trim() ? slugifyId(finalTitle) || q.id : q.id,
        title: finalTitle,
        kind: q.kind,
        platform: q.platform,
        resolution: q.resolution || 'unknown',
        size_bytes: Math.floor(q.size_bytes),
        sha256: q.sha256.toLowerCase(),
        download_url: `https://github.com/aamir-dev7/M7Wall-Wallpapers/releases/download/${cleanTag}/${encodeURIComponent(q.fileName)}`,
        thumb_url: '',
        tags: [],
        featured: false,
        enabled: true,
      };
      const invalid = validateCatalogInput(payload);
      if (invalid) {
        setComposerError(`${q.fileName}: ${invalid}`);
        return;
      }
      payloads.push(payload);
    }

    setComposerError(null);
    setComposerSuccess(null);
    setPublishing(true);
    try {
      for (const payload of payloads) {
        await onSave(payload, null);
      }
      setComposerSuccess(
        `Published ${payloads.length} wallpaper${payloads.length === 1 ? '' : 's'} to ${catalogPlatformLabel(targetPlatform)}.`,
      );
      setQueue([]);
      setOptionalTitle('');
    } catch (err) {
      setComposerError(err instanceof Error ? err.message : String(err));
    } finally {
      setPublishing(false);
    }
  }

  function openEdit(item: CatalogDoc) {
    setEditing(item);
    setEditForm({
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
    setEditError(null);
  }

  async function handleEditSave(e: React.FormEvent) {
    e.preventDefault();
    if (!editing || !editForm) return;
    const payload: CatalogInput = {
      ...editForm,
      id: editing.id,
      title: editForm.title.trim() || titleFromFileName(editing.id),
      sha256: editForm.sha256.trim().toLowerCase(),
      size_bytes: Math.floor(Number(editForm.size_bytes) || 0),
    };
    const invalid = validateCatalogInput(payload);
    if (invalid) {
      setEditError(invalid);
      return;
    }
    setEditSaving(true);
    setEditError(null);
    try {
      await onSave(payload, editing);
      setEditing(null);
      setEditForm(null);
    } catch (err) {
      setEditError(err instanceof Error ? err.message : String(err));
    } finally {
      setEditSaving(false);
    }
  }

  async function handleToggle(item: CatalogDoc, field: 'enabled' | 'featured') {
    await onSave(
      {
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
      },
      item,
    );
  }

  const filterTabs: { id: FilterTab; label: string }[] = [
    { id: 'everything', label: 'All' },
    { id: 'windows', label: 'Windows' },
    { id: 'linux', label: 'Linux' },
    { id: 'android', label: 'Android' },
    { id: 'desktop', label: 'Desktop' },
  ];

  return (
    <div className="space-y-6">
      {/* Premium Direct Drop & Publish Studio */}
      <section className="relative overflow-hidden rounded-2xl border border-violet-500/20 bg-gradient-to-br from-[#141726] via-[#10131e] to-[#0c0e17] p-5 sm:p-6 shadow-[0_20px_60px_-24px_rgba(124,58,237,0.35)]">
        <div className="pointer-events-none absolute -top-24 -right-24 h-56 w-56 rounded-full bg-violet-600/15 blur-3xl" />

        <div className="relative flex flex-wrap items-start justify-between gap-3 mb-5">
          <div>
            <h2 className="text-lg font-semibold tracking-tight text-white">
              Quick Publish
            </h2>
            <p className="text-xs text-slate-400 mt-0.5">
              Drop files, pick device, hit publish — resolution &amp; SHA-256 auto-detected.
            </p>
          </div>
          <a
            href="https://github.com/aamir-dev7/M7Wall-Wallpapers/releases"
            target="_blank"
            rel="noreferrer"
            className="h-8 px-3 rounded-lg border border-slate-700/70 bg-slate-900/70 text-[11px] text-slate-300 hover:text-white hover:border-slate-500 inline-flex items-center gap-1.5"
          >
            Releases
            <ExternalLink className="w-3 h-3" />
          </a>
        </div>

        {/* Minimal Direct Controls */}
        <div className="relative grid grid-cols-1 lg:grid-cols-12 gap-3 mb-4">
          <div className="lg:col-span-5 flex flex-wrap items-center gap-1.5 p-1 rounded-xl bg-[#090b12]/90 border border-slate-800/80">
            {DEVICE_PILLS.map((pill) => {
              const active = targetPlatform === pill.id;
              return (
                <button
                  key={pill.id}
                  type="button"
                  onClick={() => selectPlatform(pill.id)}
                  className={`flex-1 min-w-[60px] h-8 px-2.5 rounded-lg text-[11px] font-medium transition-all cursor-pointer inline-flex items-center justify-center gap-1 ${
                    active
                      ? 'bg-violet-600 text-white shadow-[0_0_16px_rgba(124,58,237,0.45)]'
                      : 'text-slate-400 hover:text-slate-100'
                  }`}
                >
                  {pill.id === 'android' ? (
                    <Smartphone className="w-3 h-3 hidden sm:block" />
                  ) : pill.id === 'windows' || pill.id === 'linux' || pill.id === 'desktop' ? (
                    <Monitor className="w-3 h-3 hidden sm:block" />
                  ) : null}
                  {pill.short}
                </button>
              );
            })}
          </div>

          <div className="lg:col-span-3 flex items-center gap-1 p-1 rounded-xl bg-[#090b12]/90 border border-slate-800/80">
            {KIND_PILLS.map((pill) => {
              const active = kindChoice === pill.id;
              return (
                <button
                  key={pill.id}
                  type="button"
                  onClick={() => selectKind(pill.id)}
                  className={`flex-1 h-8 px-2 rounded-lg text-[11px] font-medium transition-all cursor-pointer inline-flex items-center justify-center gap-1 ${
                    active
                      ? 'bg-slate-800 text-white border border-slate-600/70'
                      : 'text-slate-400 hover:text-slate-200'
                  }`}
                >
                  {pill.id === 'shader' && <Sparkles className="w-3 h-3" />}
                  {pill.id === 'video' && <Film className="w-3 h-3" />}
                  {pill.label}
                </button>
              );
            })}
          </div>

          <div className="lg:col-span-4 flex items-center gap-2">
            <input
              value={optionalTitle}
              onChange={(e) => setOptionalTitle(e.target.value)}
              maxLength={SCHEMA_LIMITS.MAX_CATALOG_TITLE}
              placeholder="Title (optional — blank = auto)"
              className="flex-1 h-10 px-3.5 rounded-xl bg-[#090b12]/90 border border-slate-800/80 text-xs text-slate-100 placeholder:text-slate-500 focus:outline-none focus:border-violet-500"
            />
            <input
              value={releaseTag}
              onChange={(e) => setReleaseTag(e.target.value)}
              title="GitHub Release Tag"
              placeholder="pack-02"
              className="w-24 h-10 px-2.5 rounded-xl bg-[#090b12]/90 border border-slate-800/80 text-[11px] font-mono text-violet-200 text-center focus:outline-none focus:border-violet-500"
            />
          </div>
        </div>

        {/* Drag & Drop Zone */}
        <div
          onDragOver={(e) => {
            e.preventDefault();
            setDragging(true);
          }}
          onDragLeave={() => setDragging(false)}
          onDrop={(e) => {
            e.preventDefault();
            setDragging(false);
            void ingestFiles(e.dataTransfer.files);
          }}
          onClick={() => fileInputRef.current?.click()}
          className={`relative rounded-2xl border-2 border-dashed transition-all px-6 py-9 text-center cursor-pointer ${
            dragging
              ? 'border-violet-400 bg-violet-600/15 scale-[1.005]'
              : 'border-slate-700/80 bg-[#090b12]/60 hover:border-violet-500/60 hover:bg-violet-950/15'
          }`}
        >
          <input
            ref={fileInputRef}
            type="file"
            multiple
            accept=".mp4,.webm,.mkv,.wgsl,.glsl,.frag"
            className="hidden"
            onChange={(e) => {
              void ingestFiles(e.target.files);
              e.target.value = '';
            }}
          />
          <div className="mx-auto mb-3 h-11 w-11 rounded-2xl bg-violet-600/15 border border-violet-500/30 flex items-center justify-center text-violet-300">
            <UploadCloud className="w-5 h-5" />
          </div>
          <p className="text-sm font-medium text-slate-100">
            {processing
              ? 'Detecting resolution & hashing...'
              : 'Drag & drop wallpapers here, or click to browse'}
          </p>
          <p className="text-[11px] text-slate-500 mt-1">
            MP4 · WebM · MKV · WGSL · GLSL &nbsp;•&nbsp; Multiple files supported &nbsp;•&nbsp; Max 250 MB
          </p>
        </div>

        {/* Queued Files Preview */}
        {queue.length > 0 && (
          <div className="relative mt-4 space-y-2.5">
            <div className="space-y-1.5 max-h-56 overflow-y-auto pr-1">
              {queue.map((q, idx) => (
                <div
                  key={`${q.fileName}-${idx}`}
                  className="flex items-center justify-between gap-3 rounded-xl border border-slate-800 bg-[#0b0d14]/90 px-3.5 py-2.5"
                >
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-2">
                      <span className="text-xs font-medium text-slate-100 truncate">
                        {queue.length === 1 && optionalTitle.trim()
                          ? optionalTitle.trim()
                          : q.title}
                      </span>
                      <span className="px-1.5 py-0.5 rounded bg-violet-500/15 border border-violet-500/30 text-[10px] font-medium text-violet-200 shrink-0">
                        {catalogPlatformLabel(q.platform)}
                      </span>
                      <span className="px-1.5 py-0.5 rounded bg-slate-800 text-[10px] font-mono uppercase text-slate-300 shrink-0">
                        {q.kind}
                      </span>
                    </div>
                    <p className="text-[11px] font-mono text-slate-500 truncate mt-0.5">
                      {q.resolution} · {formatBytes(q.size_bytes)} · {q.fileName}
                    </p>
                  </div>
                  <button
                    type="button"
                    onClick={() => setQueue((prev) => prev.filter((_, i) => i !== idx))}
                    className="h-7 w-7 rounded-lg text-slate-400 hover:text-rose-400 hover:bg-rose-950/40 inline-flex items-center justify-center shrink-0 cursor-pointer"
                  >
                    <X className="w-3.5 h-3.5" />
                  </button>
                </div>
              ))}
            </div>

            <div className="flex flex-wrap items-center justify-between gap-2 pt-1">
              <button
                type="button"
                onClick={() => {
                  void navigator.clipboard.writeText(buildUploadCli());
                  setCopiedCli(true);
                  setTimeout(() => setCopiedCli(false), 1800);
                }}
                className="h-9 px-3 rounded-xl border border-slate-700/80 bg-slate-900/70 text-[11px] text-slate-300 hover:text-white inline-flex items-center gap-1.5 cursor-pointer"
              >
                {copiedCli ? (
                  <Check className="w-3.5 h-3.5 text-emerald-400" />
                ) : (
                  <Terminal className="w-3.5 h-3.5 text-slate-400" />
                )}
                {copiedCli ? 'CLI copied!' : 'Copy GitHub upload CLI'}
                {!copiedCli && <Copy className="w-3 h-3 opacity-60" />}
              </button>

              <div className="flex items-center gap-2">
                <button
                  type="button"
                  onClick={() => setQueue([])}
                  className="h-9 px-3 rounded-xl text-xs text-slate-400 hover:text-slate-100 cursor-pointer"
                >
                  Clear
                </button>
                <button
                  type="button"
                  disabled={publishing || processing}
                  onClick={() => void handlePublishQueue()}
                  className="h-9 px-5 rounded-xl bg-gradient-to-r from-violet-600 to-fuchsia-600 hover:from-violet-500 hover:to-fuchsia-500 text-xs font-semibold text-white shadow-[0_6px_24px_-6px_rgba(124,58,237,0.7)] disabled:opacity-50 cursor-pointer"
                >
                  {publishing
                    ? 'Publishing...'
                    : `Publish ${queue.length > 1 ? `All (${queue.length})` : 'Now'}`}
                </button>
              </div>
            </div>
          </div>
        )}

        {composerError && (
          <p className="mt-3 text-xs text-rose-400 font-mono break-words">{composerError}</p>
        )}
        {composerSuccess && (
          <p className="mt-3 text-xs text-emerald-400 font-medium">{composerSuccess}</p>
        )}
      </section>

      {/* Filter Pills */}
      <div className="flex flex-wrap items-center justify-between gap-3">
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
                {tab.label}
                <span className="ml-1.5 font-mono text-[10px] opacity-70">{count}</span>
              </button>
            );
          })}
        </div>
        <span className="text-[11px] font-mono text-slate-500">
          {items.length} total in catalog
        </span>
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

      {/* Published Catalog Grid */}
      {loading && items.length === 0 ? (
        <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
          {[0, 1, 2].map((i) => (
            <div
              key={i}
              className="h-52 rounded-xl border border-slate-800 bg-[#10131e] animate-pulse"
            />
          ))}
        </div>
      ) : filteredItems.length === 0 ? (
        <div className="rounded-xl border border-slate-800/80 bg-[#10131e] p-10 text-center space-y-1">
          <p className="text-sm font-medium text-slate-200">Nothing published here yet</p>
          <p className="text-xs text-slate-500">
            Drop a wallpaper in Quick Publish above to push it live.
          </p>
        </div>
      ) : (
        <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
          {filteredItems.map((item) => (
            <div
              key={item.id}
              className={`rounded-xl border bg-[#10131e] overflow-hidden flex flex-col transition-colors hover:border-slate-700 ${
                item.enabled ? 'border-slate-800/80' : 'border-slate-800/50 opacity-60'
              }`}
            >
              <div className="aspect-video bg-gradient-to-br from-[#171a2b] to-[#0b0d14] relative flex items-center justify-center overflow-hidden">
                {item.thumb_url ? (
                  <img
                    src={item.thumb_url}
                    alt={item.title}
                    loading="lazy"
                    className="w-full h-full object-cover"
                  />
                ) : (
                  <span className="text-[11px] font-mono uppercase tracking-widest text-slate-600">
                    {item.kind}
                  </span>
                )}
                <div className="absolute top-2 left-2 flex items-center gap-1.5">
                  <span className="px-2 py-0.5 rounded-md bg-slate-950/80 border border-slate-700/70 text-[10px] font-mono uppercase text-slate-200">
                    {item.kind}
                  </span>
                  <span className="px-2 py-0.5 rounded-md bg-slate-950/80 border border-violet-500/40 text-[10px] font-medium text-violet-200">
                    {catalogPlatformLabel(item.platform)}
                  </span>
                </div>
                {item.featured && (
                  <span className="absolute top-2 right-2 p-1 rounded-md bg-amber-500/20 border border-amber-500/40 text-amber-300">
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

                <div className="mt-auto pt-2 border-t border-slate-800/80 flex items-center justify-between gap-2">
                  <div className="flex items-center gap-1">
                    <button
                      type="button"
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

      {/* Compact Edit Modal */}
      {editing && editForm && (
        <div className="fixed inset-0 z-50 bg-black/75 flex items-center justify-center p-4">
          <form
            onSubmit={handleEditSave}
            className="w-full max-w-md rounded-2xl border border-slate-800 bg-[#10131e] p-5 space-y-3.5"
          >
            <div className="flex items-center justify-between border-b border-slate-800 pb-2.5">
              <h3 className="text-sm font-semibold text-slate-100">Edit Wallpaper</h3>
              <button
                type="button"
                onClick={() => {
                  setEditing(null);
                  setEditForm(null);
                }}
                className="text-slate-400 hover:text-white cursor-pointer"
              >
                <X className="w-4 h-4" />
              </button>
            </div>

            <input
              maxLength={SCHEMA_LIMITS.MAX_CATALOG_TITLE}
              value={editForm.title}
              onChange={(e) => setEditForm({ ...editForm, title: e.target.value })}
              placeholder="Title (optional)"
              className="w-full h-9 px-3 text-xs bg-[#0b0d14] border border-slate-800 rounded-lg text-slate-100 focus:outline-none focus:border-violet-500"
            />

            <div className="grid grid-cols-2 gap-2.5">
              <select
                value={editForm.platform}
                onChange={(e) =>
                  setEditForm({ ...editForm, platform: e.target.value as CatalogPlatform })
                }
                className="h-9 px-2.5 text-xs bg-[#0b0d14] border border-slate-800 rounded-lg text-slate-100 focus:outline-none focus:border-violet-500"
              >
                {CATALOG_PLATFORMS.map((p) => (
                  <option key={p} value={p}>
                    {catalogPlatformLabel(p)}
                  </option>
                ))}
              </select>
              <select
                value={editForm.kind}
                onChange={(e) =>
                  setEditForm({ ...editForm, kind: e.target.value as CatalogKind })
                }
                className="h-9 px-2.5 text-xs bg-[#0b0d14] border border-slate-800 rounded-lg text-slate-100 focus:outline-none focus:border-violet-500"
              >
                {CATALOG_KINDS.map((k) => (
                  <option key={k} value={k}>
                    {k}
                  </option>
                ))}
              </select>
            </div>

            <input
              type="url"
              maxLength={SCHEMA_LIMITS.MAX_CATALOG_URL}
              value={editForm.thumb_url}
              onChange={(e) => setEditForm({ ...editForm, thumb_url: e.target.value })}
              placeholder="Thumbnail URL (optional)"
              className="w-full h-9 px-3 text-xs font-mono bg-[#0b0d14] border border-slate-800 rounded-lg text-slate-100 focus:outline-none focus:border-violet-500"
            />

            {editError && (
              <p className="text-xs text-rose-400 font-mono break-words">{editError}</p>
            )}

            <div className="flex justify-end gap-2 pt-2 border-t border-slate-800">
              <button
                type="button"
                onClick={() => {
                  setEditing(null);
                  setEditForm(null);
                }}
                className="h-8 px-3.5 rounded-lg border border-slate-700 text-xs text-slate-300 hover:bg-slate-800 cursor-pointer"
              >
                Cancel
              </button>
              <button
                type="submit"
                disabled={editSaving}
                className="h-8 px-4 rounded-lg bg-violet-600 text-xs font-medium text-white hover:bg-violet-500 disabled:opacity-50 cursor-pointer"
              >
                {editSaving ? 'Saving...' : 'Save'}
              </button>
            </div>
          </form>
        </div>
      )}
    </div>
  );
}
