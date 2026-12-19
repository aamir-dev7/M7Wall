import type { Timestamp } from 'firebase/firestore';

export const PLATFORMS = ['windows', 'linux', 'android'] as const;
export type Platform = (typeof PLATFORMS)[number];
export type PlatformFilter = 'all' | Platform;

export const SEVERITIES = ['PANIC', 'ERROR', 'WARN'] as const;
export type Severity = (typeof SEVERITIES)[number];

export const CRASH_STATUSES = ['open', 'resolved', 'ignored'] as const;
export type CrashStatus = (typeof CRASH_STATUSES)[number];

export const CRASH_SOURCES = ['daemon', 'studio', 'android', 'linux'] as const;
export type CrashSource = (typeof CRASH_SOURCES)[number];

export const GPU_VENDORS = [
  'nvidia',
  'amd',
  'intel',
  'qualcomm',
  'arm_mali',
  'apple',
  'software',
  'other',
  'unknown',
] as const;
export type GpuVendor = (typeof GPU_VENDORS)[number];

export const GPU_BACKENDS = [
  'dx12',
  'vulkan',
  'gles',
  'warp',
  'other',
  'unknown',
] as const;
export type GpuBackend = (typeof GPU_BACKENDS)[number];

export const ARCHES = ['x86_64', 'aarch64', 'x86', 'arm', 'unknown'] as const;
export type Arch = (typeof ARCHES)[number];

export const FPS_MODES = ['auto', '30', '60', 'unknown'] as const;
export type FpsMode = (typeof FPS_MODES)[number];

export const SCALING_MODES = [
  'fill',
  'fit',
  'stretch',
  'span',
  'unknown',
] as const;
export type ScalingMode = (typeof SCALING_MODES)[number];

// Verbatim limits mirrored from firebase-blueprint.json & firestore.rules.
export const SCHEMA_LIMITS = {
  MAX_BANNER_TEXT: 140,
  MAX_CRASH_MESSAGE: 400,
  MAX_NOTES_SUMMARY: 280,
  MAX_RELEASE_URL: 200,
  MAX_VERSION: 16,
  PAGE_SIZE: 50,
  MAX_INSIGHTS_SAMPLE: 250,
} as const;

export const OPTIONAL_SEMVER_REGEX = /^([0-9]{1,3}\.[0-9]{1,3}\.[0-9]{1,3})?$/;
export const RELEASE_URL_REGEX =
  /^(https:\/\/github\.com\/aamir-dev7\/M7Wall(\/.*)?)?$/;

export interface HeartbeatDoc {
  id: string;
  install_hash: string;
  platform: Platform;
  version: string;
  os_family: string;
  os_build: string;
  arch: Arch;
  gpu_vendor: GpuVendor;
  gpu_backend: GpuBackend;
  display_count: number;
  primary_res: string;
  fps_mode: FpsMode;
  scaling_mode: ScalingMode;
  audio_reactive: boolean;
  has_video: boolean;
  has_shader: boolean;
  created_at: Timestamp | null;
}

export interface CrashDoc {
  id: string;
  signature_hash: string;
  platform: Platform;
  version: string;
  severity: Severity;
  source: CrashSource;
  message: string;
  os_build: string;
  gpu_vendor: GpuVendor;
  gpu_backend: GpuBackend;
  display_count: number;
  status: CrashStatus;
  created_at: Timestamp | null;
}

export interface RemoteConfigDoc {
  banner_enabled: boolean;
  banner_text: string;
  pause_auto_update: boolean;
  recommended_version: string;
  disable_acrylic_default: boolean;
  updated_at: Timestamp | null;
}

export interface ReleaseDoc {
  platform: Platform;
  latest_version: string;
  release_url: string;
  notes_summary: string;
  updated_at: Timestamp | null;
}

export const DEFAULT_REMOTE_CONFIG: RemoteConfigDoc = {
  banner_enabled: false,
  banner_text: '',
  pause_auto_update: false,
  recommended_version: '',
  disable_acrylic_default: false,
  updated_at: null,
};

export function emptyRelease(platform: Platform): ReleaseDoc {
  return {
    platform,
    latest_version: '',
    release_url: '',
    notes_summary: '',
    updated_at: null,
  };
}

export function platformLabel(platform: Platform | PlatformFilter): string {
  switch (platform) {
    case 'all':
      return 'All Platforms';
    case 'windows':
      return 'Windows';
    case 'linux':
      return 'Linux';
    case 'android':
      return 'Android';
  }
}

export function formatTimestamp(ts: Timestamp | null): string {
  if (!ts) return '—';
  const date = ts.toDate();
  return date.toISOString().replace('T', ' ').slice(0, 16) + ' UTC';
}

export function formatRelativeTime(ts: Timestamp | null): string {
  if (!ts) return '—';
  const diffSec = Math.max(0, Math.floor((Date.now() - ts.toMillis()) / 1000));
  if (diffSec < 60) return `${diffSec}s ago`;
  const diffMin = Math.floor(diffSec / 60);
  if (diffMin < 60) return `${diffMin}m ago`;
  const diffHr = Math.floor(diffMin / 60);
  if (diffHr < 48) return `${diffHr}h ago`;
  return `${Math.floor(diffHr / 24)}d ago`;
}

export function validateRemoteConfigInput(input: {
  banner_enabled: boolean;
  banner_text: string;
  pause_auto_update: boolean;
  recommended_version: string;
  disable_acrylic_default: boolean;
}): string | null {
  if (input.banner_text.length > SCHEMA_LIMITS.MAX_BANNER_TEXT) {
    return `Banner text must be ${SCHEMA_LIMITS.MAX_BANNER_TEXT} characters or fewer.`;
  }
  if (input.banner_enabled && input.banner_text.trim().length === 0) {
    return 'Enter banner text before enabling the banner.';
  }
  if (
    input.recommended_version.length > SCHEMA_LIMITS.MAX_VERSION ||
    !OPTIONAL_SEMVER_REGEX.test(input.recommended_version)
  ) {
    return 'Recommended version must be empty or strict semver (e.g. 0.1.5).';
  }
  return null;
}

export function validateReleaseInput(input: {
  latest_version: string;
  release_url: string;
  notes_summary: string;
}): string | null {
  if (
    input.latest_version.length > SCHEMA_LIMITS.MAX_VERSION ||
    !OPTIONAL_SEMVER_REGEX.test(input.latest_version)
  ) {
    return 'Latest version must be empty or strict semver (e.g. 0.1.5).';
  }
  if (
    input.release_url.length > SCHEMA_LIMITS.MAX_RELEASE_URL ||
    !RELEASE_URL_REGEX.test(input.release_url)
  ) {
    return 'Release URL must be empty or point to https://github.com/aamir-dev7/M7Wall/...';
  }
  if (input.notes_summary.length > SCHEMA_LIMITS.MAX_NOTES_SUMMARY) {
    return `Notes summary must be ${SCHEMA_LIMITS.MAX_NOTES_SUMMARY} characters or fewer.`;
  }
  return null;
}

export function buildGitHubIssueMarkdown(crash: CrashDoc): string {
  return [
    `### [${crash.severity}] ${crash.platform} v${crash.version} (${crash.source})`,
    '',
    `- **Signature:** \`${crash.signature_hash.slice(0, 16)}\``,
    `- **OS Build:** \`${crash.os_build}\``,
    `- **GPU:** \`${crash.gpu_vendor}\` / \`${crash.gpu_backend}\``,
    `- **Displays:** ${crash.display_count}`,
    `- **First Seen:** ${formatTimestamp(crash.created_at)}`,
    '',
    '#### Redacted Message',
    '```text',
    crash.message,
    '```',
  ].join('\n');
}
