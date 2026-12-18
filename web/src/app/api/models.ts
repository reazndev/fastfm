/** Shapes the web API at `/app/api` returns, as `crates/web/src/views.rs` and the handlers define them. */

export type Role = 'admin' | 'user';
export type AccountStatus = 'pending' | 'active' | 'disabled';
export type KeyScope = 'read' | 'read_write';
export type SignupMode = 'approval' | 'open' | 'closed';
export type JobStatus = 'queued' | 'running' | 'done' | 'failed';
/** An import's status; `private` when the profile hides its listening history. */
export type ImportStatus = JobStatus | 'private';

export interface Account {
  id: number;
  username: string;
  role: Role;
  status: AccountStatus;
  lastfmUser: string | null;
  createdAt: number;
}

export interface AdminAccount extends Account {
  scrobbles: number;
  requests: number;
  ingressBytes: number;
  egressBytes: number;
}

export interface TrackedProfile {
  id: number;
  username: string;
  scrobbles: number;
  cursor: number;
  import: ImportView | null;
}

export interface ProfileRequests {
  requester: string;
  profile: string;
  requests: number;
}

export interface ProfilePage {
  profileRequests: ProfileRequests[];
  nextOffset: number | null;
}

export interface AdminReport extends ProfilePage {
  accounts: AdminAccount[];
  storageBytes: number;
}

export interface ApiKey {
  key: string;
  secret: string;
  label: string;
  scope: KeyScope;
  createdAt: number;
  lastUsed: number | null;
}

export interface ImportView {
  status: ImportStatus;
  imported: number;
  estimatedTotal: number;
  error: string | null;
}

export interface SyncView {
  /** Everything before this Unix time is mirrored. */
  cursor: number;
  scrobbles: number;
}

export interface WritesView {
  forwarding: boolean;
  queued: number;
  failed: number;
  heldLocally: number;
  lastError: string | null;
}

export interface LinkStatus {
  username: string | null;
  authorized: boolean;
  ownKey: boolean;
  credentials: {
    /** Whether this server asks every account for its own Last.fm key before linking. */
    ownKeyRequired: boolean;
    /** Set when saved credentials could not be read and must be entered again. */
    error: string | null;
  };
  import: ImportView | null;
  sync: SyncView | null;
  writes: WritesView;
}

export interface InstanceSettings {
  signupMode: SignupMode;
  requireOwnKey: boolean;
  lastfmKeyPool: { keys: number; canSign: boolean };
}

/** What the sign-up form will do, from the public `GET /signup-mode`. */
export interface SignupInfo {
  mode: SignupMode;
  hasAccounts: boolean;
  setupTokenRequired: boolean;
}

export interface AuthRequest {
  apiKey: string;
  label: string | null;
  owner: string | null;
  expiresAt: number;
  approved: boolean;
}
