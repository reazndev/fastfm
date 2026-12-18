import { ChangeDetectionStrategy, Component, input, output, signal } from '@angular/core';
import { FormsModule } from '@angular/forms';
import { RubyButton } from '@reazndev/ruby-ui/actions';
import { RubyFieldImports } from '@reazndev/ruby-ui/fields';
import { RubySelect } from '@reazndev/ruby-ui/pickers';

import { KeyScope } from '../../api/models';
import { ErrorNotice } from '../../shared/error-notice';

/** A label and a scope for a new key. */
@Component({
  selector: 'app-key-form',
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [RubyButton, RubyFieldImports, RubySelect, FormsModule, ErrorNotice],
  template: `
    <form class="stack" (ngSubmit)="submit()">
      <div class="row fields">
        <label class="field grow">
          Label
          <ruby-field
            ><input
              rubyInput
              name="label"
              required
              maxlength="64"
              placeholder="Phone scrobbler"
              [(ngModel)]="label"
          /></ruby-field>
        </label>
        <div class="field">
          Access
          <ruby-select
            aria-label="Access"
            [options]="scopes"
            [value]="scope()"
            (valueChange)="$event && scope.set($event)"
          />
        </div>
      </div>
      <app-error-notice [error]="error()" />
      <button
        type="submit"
        rubyButton
        variant="primary"
        [loading]="busy()"
        [disabled]="!label().trim()"
      >
        Create key
      </button>
    </form>
  `,
  styles: `
    .fields {
      align-items: end;
    }
    .grow {
      flex: 1 1 200px;
    }
  `,
})
export class KeyForm {
  readonly busy = input(false);
  readonly error = input<unknown>(null);
  readonly created = output<{ label: string; scope: KeyScope }>();
  protected readonly label = signal('');
  protected readonly scopes = [
    { value: 'read', label: 'Read only' },
    { value: 'read_write', label: 'Read and scrobble' },
  ] as const;
  protected readonly scope = signal<KeyScope>('read');

  protected submit(): void {
    this.created.emit({ label: this.label().trim(), scope: this.scope() });
    this.label.set('');
  }
}
