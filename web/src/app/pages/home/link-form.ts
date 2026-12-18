import { ChangeDetectionStrategy, Component, input, output } from '@angular/core';
import { ProfileForm } from '../../shared/profile-form';

/** The Last.fm username to mirror, with the one action that starts it all. */
@Component({
  selector: 'app-link-form',
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [ProfileForm],
  template: `
    <div class="stack">
      <h1>Mirror your Last.fm profile</h1>
      <p class="muted">
        This server imports your scrobbles and keeps them in sync. Reading needs only your public
        profile.
      </p>
    </div>
    <app-profile-form
      action="Start import"
      [busy]="busy()"
      [error]="error()"
      (linked)="linked.emit($event)"
    />
  `,
  styles: `
    :host {
      display: flex;
      flex-direction: column;
      gap: var(--space-6);
    }
  `,
})
export class LinkForm {
  readonly busy = input(false);
  readonly error = input<unknown>(null);
  readonly linked = output<string>();
}
