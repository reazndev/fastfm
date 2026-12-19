import {
  ChangeDetectionStrategy,
  Component,
  effect,
  inject,
  input,
  linkedSignal,
  resource,
  signal,
} from '@angular/core';
import { RouterLink } from '@angular/router';
import { type TrackedProfile } from '@api/models';
import { ProfilesService } from '@api/profiles.service';
import { RubyButton, RubyLink } from '@reazndev/ruby-ui/actions';
import { type RubyColumn, RubyTableImports } from '@reazndev/ruby-ui/data';
import { RubyBadge, RubyProgress } from '@reazndev/ruby-ui/display';
import { RubyEmptyState } from '@reazndev/ruby-ui/feedback';
import { rubyUserMinus } from '@reazndev/ruby-ui/icons';

import { ConfirmButton } from '@shared/confirm-button';
import { ErrorNotice } from '@shared/error-notice';
import { formatCount, formatTime } from '@shared/format';
import { Loading } from '@shared/loading';
import { ProfileForm } from '@shared/profile-form';

@Component({
  selector: 'app-profiles-page',
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [
    RouterLink,
    RubyButton,
    RubyLink,
    RubyTableImports,
    RubyBadge,
    RubyProgress,
    RubyEmptyState,
    ConfirmButton,
    ErrorNotice,
    Loading,
    ProfileForm,
  ],
  templateUrl: './profiles.html',
  styles: `
    app-profile-form {
      display: block;
      max-width: 32rem;
    }
    .progress {
      display: grid;
      gap: var(--space-1);
      min-width: 8rem;
    }
    app-confirm-button {
      display: flex;
      justify-content: flex-end;
    }
  `,
})
export class ProfilesPage {
  private readonly service = inject(ProfilesService);
  readonly instance = input.required<boolean>();
  readonly profile = input<string>();
  protected readonly username = linkedSignal(() => {
    const name = this.profile();
    return typeof name === 'string' ? name : '';
  });
  protected readonly profiles = resource({
    params: () => this.instance(),
    loader: ({ params }) => this.service.list(params),
  });
  protected readonly working = signal<number | 'add' | null>(null);
  protected readonly error = signal<unknown>(null);
  protected readonly remove = rubyUserMinus;
  protected readonly count = formatCount;
  protected readonly time = formatTime;
  protected readonly columns: Array<RubyColumn<TrackedProfile>> = [
    { key: 'username', label: 'Last.fm profile' },
    { key: 'import', label: 'Status' },
    { key: 'scrobbles', label: 'Scrobbles', numeric: true },
    { key: 'cursor', label: 'Mirrored up to' },
    { key: 'actions', label: 'Actions', numeric: true },
  ];

  constructor() {
    effect((onCleanup) => {
      if (!this.profiles.hasValue() || this.profiles.isLoading() || this.working() !== null) {
        return;
      }
      const rows = this.profiles.value();
      if (rows.length === 0) {
        return;
      }
      const importing = rows.some(
        (row) => !row.import || ['queued', 'running'].includes(row.import.status),
      );
      const timer = setTimeout(() => this.profiles.reload(), importing ? 3000 : 30000);
      onCleanup(() => clearTimeout(timer));
    });
  }

  protected async change(target: number | string): Promise<void> {
    if (this.working() !== null) {
      return;
    }
    this.working.set(typeof target === 'string' ? 'add' : target);
    this.error.set(null);
    try {
      if (typeof target === 'string') {
        await this.service.track(this.instance(), target);
        this.username.set('');
      } else {
        await this.service.stopTracking(this.instance(), target);
      }
      this.profiles.reload();
    } catch (error) {
      this.error.set(error);
    } finally {
      this.working.set(null);
    }
  }
}
