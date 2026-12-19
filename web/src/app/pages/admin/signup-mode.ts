import { ChangeDetectionStrategy, Component, input, output } from '@angular/core';
import { type SignupMode } from '@api/models';
import { RubyRadioGroupImports } from '@reazndev/ruby-ui/choice';

const MODES: Array<{ mode: SignupMode; label: string; hint: string }> = [
  { mode: 'approval', label: 'Approval', hint: 'You approve each new account.' },
  { mode: 'open', label: 'Open', hint: 'Anyone can sign up and use the server at once.' },
  { mode: 'closed', label: 'Closed', hint: 'Nobody new can sign up.' },
];

/** The instance's sign-up mode as three radio choices. */
@Component({
  imports: [RubyRadioGroupImports],
  selector: 'app-signup-mode',
  changeDetection: ChangeDetectionStrategy.OnPush,
  styles: `
    ruby-radio span {
      margin-inline-start: var(--space-2);
    }
  `,
  template: `
    <ruby-radio-group
      aria-label="Who can create an account"
      [value]="mode()"
      (valueChange)="$event && picked.emit($event)"
    >
      @for (option of modes; track option.mode) {
        <ruby-radio [value]="option.mode">
          {{ option.label }} <span class="muted small">{{ option.hint }}</span>
        </ruby-radio>
      }
    </ruby-radio-group>
  `,
})
export class SignupModePicker {
  readonly mode = input.required<SignupMode>();
  readonly picked = output<SignupMode>();
  protected readonly modes = MODES;
}
