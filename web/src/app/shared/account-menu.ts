import { ChangeDetectionStrategy, Component, input, output } from '@angular/core';
import { RouterLink } from '@angular/router';
import { type Account } from '@api/models';
import { RubyButton } from '@reazndev/ruby-ui/actions';
import { rubyChevronDown } from '@reazndev/ruby-ui/icons';
import { RubyMenuImports } from '@reazndev/ruby-ui/overlays';

@Component({
  selector: 'app-account-menu',
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [RubyButton, RubyMenuImports, RouterLink],
  template: `
    <button
      type="button"
      rubyButton
      variant="ghost"
      [iconEnd]="chevron"
      [rubyMenuTrigger]="menu"
      rubyMenuTriggerPlacement="bottom-end"
    >
      {{ account().username }}
    </button>
    <ng-template #menu>
      <ruby-menu>
        @if (account().status === 'active') {
          <a rubyMenuItem routerLink="/settings">Settings</a>
        }
        <button type="button" rubyMenuItem (click)="loggedOut.emit()">Log out</button>
      </ruby-menu>
    </ng-template>
  `,
})
export class AccountMenu {
  readonly account = input.required<Account>();
  readonly loggedOut = output();
  protected readonly chevron = rubyChevronDown;
}
