import { ChangeDetectionStrategy, Component, input, output, viewChild } from '@angular/core';
import { RubyButton, RubyIconButton } from '@reazndev/ruby-ui/actions';
import { type RubyIconData } from '@reazndev/ruby-ui/icons';
import { RubyPopoverImports, RubyTooltipTrigger } from '@reazndev/ruby-ui/overlays';
import { NgpPopoverTrigger } from 'ng-primitives/popover';

/** The confirmation floats above its row so the table keeps its column widths. */
@Component({
  imports: [RubyTooltipTrigger, RubyButton, RubyIconButton, RubyPopoverImports],
  selector: 'app-confirm-button',
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    @if (icon(); as symbol) {
      <button
        type="button"
        rubyIconButton
        variant="ghost"
        size="sm"
        [icon]="symbol"
        [aria-label]="label()"
        [rubyTooltip]="label()"
        [disabled]="busy()"
        [rubyPopoverTrigger]="panel"
      ></button>
    } @else {
      <button
        type="button"
        rubyButton
        variant="ghost"
        size="sm"
        [disabled]="busy()"
        [rubyPopoverTrigger]="panel"
      >
        {{ label() }}
      </button>
    }
    <ng-template #panel>
      <ruby-popover>
        <div class="stack" role="group" [attr.aria-label]="question()">
          <p>{{ question() }}</p>
          <div class="row">
            <button type="button" rubyButton variant="ghost" size="sm" (click)="trigger().hide()">
              Cancel
            </button>
            <button
              type="button"
              rubyButton
              variant="danger"
              size="sm"
              [disabled]="busy()"
              (click)="trigger().hide(); confirmed.emit()"
            >
              {{ confirmLabel() }}
            </button>
          </div>
        </div>
      </ruby-popover>
    </ng-template>
  `,
})
export class ConfirmButton {
  readonly icon = input<RubyIconData>();
  readonly label = input.required<string>();
  readonly question = input.required<string>();
  readonly confirmLabel = input.required<string>();
  readonly busy = input(false);
  readonly confirmed = output();
  protected readonly trigger = viewChild.required(NgpPopoverTrigger);
}
