import {
  ChangeDetectionStrategy,
  Component,
  computed,
  inject,
  resource,
  signal,
} from '@angular/core';
import { RouterLink } from '@angular/router';
import { type AccountAction, AdminService } from '@api/admin.service';
import {
  type Account,
  type AdminAccount,
  type InstanceSettings,
  type ProfileRequests,
  type SignupMode,
} from '@api/models';
import { SessionService } from '@api/session.service';
import { RubyButton, RubyLink } from '@reazndev/ruby-ui/actions';
import { RubySwitch } from '@reazndev/ruby-ui/choice';
import { type RubyColumn, RubyTableImports } from '@reazndev/ruby-ui/data';
import { RubyBadge } from '@reazndev/ruby-ui/display';
import { RubyEmptyState } from '@reazndev/ruby-ui/feedback';
import { RubySettingsImports } from '@reazndev/ruby-ui/patterns';

import { ErrorNotice } from '@shared/error-notice';
import { formatBytes, formatCount, formatStorage, formatTime } from '@shared/format';
import { Loading } from '@shared/loading';

import { AccountActions, type AccountChange } from './account-actions';
import { SignupModePicker } from './signup-mode';

/** Pending accounts first, then the rest oldest first. */
export function byPendingFirst<T extends Account>(accounts: T[]): T[] {
  const rank = (account: Account) => (account.status === 'pending' ? 0 : 1);
  return [...accounts].sort((a, b) =>
    rank(a) === rank(b) ? a.createdAt - b.createdAt : rank(a) - rank(b),
  );
}

@Component({
  selector: 'app-admin-page',
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [
    RouterLink,
    RubyLink,
    RubySettingsImports,
    RubyEmptyState,
    RubyBadge,
    RubyTableImports,
    RubySwitch,
    RubyButton,
    AccountActions,
    ErrorNotice,
    Loading,
    SignupModePicker,
  ],
  templateUrl: './admin.html',
  styles: `
    .identity .row {
      gap: var(--space-1);
    }
    .identity {
      justify-items: start;
      display: grid;
      gap: 2px;
      padding-block: 8px;
      overflow-wrap: anywhere;
      white-space: normal;
    }
  `,
})
export class AdminPage {
  protected readonly count = formatCount;
  protected readonly time = formatTime;
  protected readonly bytes = formatBytes;
  protected readonly storage = formatStorage;
  protected readonly statusText = { pending: 'Pending', active: 'Active', disabled: 'Disabled' };
  protected readonly columns: Array<RubyColumn<AdminAccount>> = [
    { key: 'username', label: 'Account' },
    { key: 'lastfmUser', label: 'Last.fm', value: (row) => row.lastfmUser ?? 'Not linked' },
    { key: 'scrobbles', label: 'Scrobbles', numeric: true },
    { key: 'requests', label: 'Requests (30d)', numeric: true },
    { key: 'ingressBytes', label: 'In (30d)', numeric: true },
    { key: 'egressBytes', label: 'Out (30d)', numeric: true },
    { key: 'actions', label: 'Actions', numeric: true },
  ];
  protected readonly requestColumns: Array<RubyColumn<ProfileRequests>> = [
    { key: 'profile', label: 'Last.fm profile' },
    { key: 'requester', label: 'Requested by' },
    { key: 'requests', label: 'Requests', numeric: true },
  ];

  private readonly admin = inject(AdminService);
  protected readonly session = inject(SessionService);
  protected readonly accounts = resource({ loader: () => this.admin.accounts() });
  protected readonly settings = resource({ loader: () => this.admin.settings() });
  protected readonly sorted = computed(() =>
    this.accounts.hasValue() ? byPendingFirst(this.accounts.value().accounts) : [],
  );
  protected readonly pending = computed(
    () => this.sorted().filter((account) => account.status === 'pending').length,
  );
  protected readonly working = signal<number | null>(null);
  protected readonly accountError = signal<unknown>(null);
  protected readonly modeError = signal<unknown>(null);

  protected readonly loadingMore = signal(false);
  protected readonly profileError = signal<unknown>(null);

  protected async showMore(): Promise<void> {
    const report = this.accounts.value();
    if (!report || report.nextOffset === null || this.loadingMore()) {
      return;
    }
    this.loadingMore.set(true);
    this.profileError.set(null);
    try {
      const page = await this.admin.profiles(report.nextOffset);
      if (this.accounts.value() !== report || this.accounts.isLoading()) {
        return;
      }
      const rows = new Map<string, ProfileRequests>();
      for (const row of [...report.profileRequests, ...page.profileRequests]) {
        rows.set(JSON.stringify([row.requester, row.profile.toLowerCase()]), row);
      }
      this.accounts.set({
        ...report,
        profileRequests: [...rows.values()],
        nextOffset: page.nextOffset,
      });
    } catch (error) {
      this.profileError.set(error);
    } finally {
      this.loadingMore.set(false);
    }
  }

  protected status(user: Account): string {
    return this.statusText[user.status];
  }

  protected async change(account: Account, change: AccountChange): Promise<void> {
    this.working.set(account.id);
    this.accountError.set(null);
    try {
      await (change.kind === 'role'
        ? this.admin.setRole(account.id, change.role)
        : this.admin.act(account.id, change.kind satisfies AccountAction));
      this.accounts.reload();
    } catch (error) {
      this.accountError.set(error);
    } finally {
      this.working.set(null);
    }
  }

  protected setMode(mode: SignupMode): Promise<void> {
    return this.saveSettings(() => this.admin.setSignupMode(mode));
  }

  protected setRequireOwnKey(required: boolean): Promise<void> {
    return this.saveSettings(() => this.admin.setRequireOwnKey(required));
  }

  private async saveSettings(save: () => Promise<InstanceSettings>): Promise<void> {
    this.modeError.set(null);
    try {
      this.settings.set(await save());
    } catch (error) {
      this.modeError.set(error);
      this.settings.reload();
    }
  }
}
