import { ChangeDetectionStrategy, Component, computed, inject } from '@angular/core';
import { Router, RouterLink, RouterLinkActive, RouterOutlet } from '@angular/router';
import { RubyButton } from '@reazndev/ruby-ui/actions';

import { AccountMenu } from './shared/account-menu';
import { SessionService } from './api/session.service';

/** The top bar and the current page. */
@Component({
  selector: 'app-root',
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [RubyButton, AccountMenu, RouterOutlet, RouterLink, RouterLinkActive],
  templateUrl: './app.html',
  styleUrl: './app.css',
})
export class App {
  private readonly router = inject(Router);
  protected readonly session = inject(SessionService);

  protected readonly links = computed(() => [
    { path: '/', label: 'Home' },
    { path: '/keys', label: 'Keys' },
    { path: '/profiles', label: 'Profiles' },
    ...(this.session.isAdmin() ? [{ path: '/admin', label: 'Admin' }] : []),
  ]);

  protected async logout(): Promise<void> {
    await this.session.logout();
    await this.router.navigateByUrl('/login');
  }
}
