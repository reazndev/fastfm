import { ChangeDetectionStrategy, Component, input } from '@angular/core';
import { RouterLink } from '@angular/router';
import { RubyCopyButton, RubyLink } from '@reazndev/ruby-ui/actions';
import { RubyTooltipTrigger } from '@reazndev/ruby-ui/overlays';
import { RubySurface } from '@reazndev/ruby-ui/layout';

/** How to point a Last.fm client at this server. */
@Component({
  selector: 'app-client-setup',
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [RubyTooltipTrigger, RubyLink, RubySurface, RubyCopyButton, RouterLink],
  styles: '.address { padding: var(--space-2) var(--space-4); }',
  template: `
    <section class="section" aria-labelledby="client-heading">
      <h2 id="client-heading">Use this server</h2>
      <p class="muted">
        In your app or scrobbler, replace
        <span class="mono">https://ws.audioscrobbler.com/2.0/</span> with this address, and use an
        <a rubyLink routerLink="/keys">API key</a> from this server.
      </p>
      <div class="row address" rubySurface="-1">
        <span class="mono grow">{{ baseUrl() }}</span>
        <button
          type="button"
          rubyCopyButton
          [value]="baseUrl()"
          aria-label="Copy the API address"
          rubyTooltip="Copy the API address"
        ></button>
      </div>
    </section>
  `,
})
export class ClientSetup {
  readonly baseUrl = input.required<string>();
}
