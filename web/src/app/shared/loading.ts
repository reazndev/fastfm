import { ChangeDetectionStrategy, Component } from '@angular/core';
import { RubySpinner } from '@reazndev/ruby-ui/feedback';

/** What a section shows while its data loads. */
@Component({
  selector: 'app-loading',
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [RubySpinner],
  template: `<ruby-spinner label="Loading" />`,
})
export class Loading {}
