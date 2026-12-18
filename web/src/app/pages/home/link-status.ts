import { ChangeDetectionStrategy, Component, computed, input, output } from '@angular/core';
import { RouterLink } from '@angular/router';
import { RubyButton, RubyLink } from '@reazndev/ruby-ui/actions';
import { RubyProgress, RubyBadge, RubyDescriptionList } from '@reazndev/ruby-ui/display';
import { RubyAlert } from '@reazndev/ruby-ui/feedback';

import { LinkStatus } from '../../api/models';
import { formatCount, formatTime } from '../../shared/format';

/** Import progress, live sync and write forwarding for the linked Last.fm user. */
@Component({
  selector: 'app-link-status',
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [
    RubyLink,
    RubyDescriptionList,
    RubyProgress,
    RubyBadge,
    RubyAlert,
    RubyButton,
    RouterLink,
  ],
  templateUrl: './link-status.html',
  styles: `
    :host {
      display: flex;
      flex-direction: column;
      gap: var(--space-8);
    }
  `,
})
export class LinkStatusView {
  readonly status = input.required<LinkStatus>();
  readonly retrying = input(false);
  /** Asks to retry an import that a private profile stopped. */
  readonly retried = output();
  protected readonly count = formatCount;
  protected readonly time = formatTime;
  protected readonly profileUrl = computed(
    () => `https://www.last.fm/user/${encodeURIComponent(this.status().username ?? '')}`,
  );
  /** Pending, failed and held writes, only the ones there are. */
  protected readonly backlog = computed(() => {
    const writes = this.status().writes;
    return [
      { label: 'Waiting to send', value: writes.queued },
      { label: 'Failed', value: writes.failed },
      { label: 'Kept here only', value: writes.heldLocally },
    ].filter((item) => item.value > 0);
  });
}
