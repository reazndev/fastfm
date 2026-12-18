import { ChangeDetectionStrategy, Component, input, output } from '@angular/core';
import { RubyIconButton } from '@reazndev/ruby-ui/actions';
import { RubyTooltipTrigger } from '@reazndev/ruby-ui/overlays';

import {
  rubyCheck,
  rubyX,
  rubyShieldPlus,
  rubyShieldMinus,
  rubyBan,
  rubyUserCheck,
} from '@reazndev/ruby-ui/icons';
import { AccountAction } from '../../api/admin.service';
import { Account, Role } from '../../api/models';
import { ConfirmButton } from '../../shared/confirm-button';

/** What an admin asked to do to an account. */
export type AccountChange = { kind: AccountAction } | { kind: 'role'; role: Role };

/** Actions available for the account in this row. */
@Component({
  selector: 'app-account-actions',
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [RubyTooltipTrigger, RubyIconButton, ConfirmButton],
  styles: `
    :host {
      display: block;
      margin-inline-start: auto;
    }
    .row {
      justify-content: flex-end;
      gap: 4px;
      flex-wrap: nowrap;
    }
  `,
  template: `
    @let a = account();
    <div class="row" role="group" [attr.aria-label]="a.username">
      @switch (a.status) {
        @case ('pending') {
          <button
            type="button"
            rubyIconButton
            variant="ghost"
            size="sm"
            aria-label="Approve"
            rubyTooltip="Approve"
            [icon]="icons.approve"
            [disabled]="busy()"
            (click)="emit('approve')"
          ></button>
          <app-confirm-button
            label="Reject"
            [icon]="icons.reject"
            question="Delete this account?"
            confirmLabel="Reject"
            [busy]="busy()"
            (confirmed)="emit('reject')"
          />
        }
        @case ('active') {
          @let label = a.role === 'admin' ? 'Remove admin role' : 'Make admin';
          <button
            type="button"
            rubyIconButton
            variant="ghost"
            size="sm"
            [disabled]="busy()"
            [aria-label]="label"
            [rubyTooltip]="label"
            [icon]="a.role === 'admin' ? icons.demote : icons.promote"
            (click)="toggleRole()"
          ></button>
          @if (!self()) {
            <app-confirm-button
              label="Disable"
              [icon]="icons.disable"
              question="Stop sync and reject its keys?"
              confirmLabel="Disable"
              [busy]="busy()"
              (confirmed)="emit('disable')"
            />
          }
        }
        @case ('disabled') {
          <button
            type="button"
            rubyIconButton
            variant="ghost"
            size="sm"
            [disabled]="busy()"
            (click)="emit('enable')"
            aria-label="Enable"
            rubyTooltip="Enable"
            [icon]="icons.enable"
          ></button>
        }
      }
    </div>
  `,
})
export class AccountActions {
  protected readonly icons = {
    approve: rubyCheck,
    reject: rubyX,
    promote: rubyShieldPlus,
    demote: rubyShieldMinus,
    disable: rubyBan,
    enable: rubyUserCheck,
  };
  readonly account = input.required<Account>();
  readonly self = input(false);
  readonly busy = input(false);
  readonly changed = output<AccountChange>();
  protected emit(kind: AccountAction): void {
    this.changed.emit({ kind });
  }

  protected toggleRole(): void {
    const role: Role = this.account().role === 'admin' ? 'user' : 'admin';
    this.changed.emit({ kind: 'role', role });
  }
}
