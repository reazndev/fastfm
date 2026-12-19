import { ChangeDetectionStrategy, Component, input, model, output } from '@angular/core';
import { FormsModule } from '@angular/forms';
import { RubyButton } from '@reazndev/ruby-ui/actions';
import { RubyFieldImports } from '@reazndev/ruby-ui/fields';

import { ErrorNotice } from './error-notice';

@Component({
  selector: 'app-profile-form',
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [RubyButton, RubyFieldImports, FormsModule, ErrorNotice],
  template: `
    <form class="stack" (ngSubmit)="submit()">
      <label class="field">
        Last.fm username
        <ruby-field
          ><input
            rubyInput
            name="lastfm"
            required
            maxlength="64"
            autocapitalize="off"
            spellcheck="false"
            [(ngModel)]="username"
        /></ruby-field>
      </label>
      <app-error-notice [error]="error()" />
      <button
        type="submit"
        rubyButton
        variant="primary"
        [loading]="busy()"
        [disabled]="!username().trim()"
      >
        {{ action() }}
      </button>
    </form>
  `,
})
export class ProfileForm {
  readonly action = input.required<string>();
  readonly username = model('');
  readonly busy = input(false);
  readonly error = input<unknown>(null);
  readonly linked = output<string>();

  protected submit(): void {
    const name = this.username().trim();
    if (name !== '' && !this.busy()) {
      this.linked.emit(name);
    }
  }
}
