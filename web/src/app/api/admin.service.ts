import { inject, Injectable } from '@angular/core';

import { ApiClient } from './api-client';
import {
  type AdminReport,
  type InstanceSettings,
  type ProfilePage,
  type Role,
  type SignupMode,
} from './models';

/** What an admin can do to an account with a plain `POST`. */
export type AccountAction = 'approve' | 'reject' | 'disable' | 'enable';

/** Accounts and instance settings, for admins. */
@Injectable({ providedIn: 'root' })
export class AdminService {
  private readonly api = inject(ApiClient);

  accounts(): Promise<AdminReport> {
    return this.api.get<AdminReport>('/admin/accounts');
  }

  profiles(offset: number): Promise<ProfilePage> {
    return this.api.get<ProfilePage>('/admin/profile-requests', { offset: String(offset) });
  }

  act(id: number, action: AccountAction): Promise<void> {
    return this.api.post(`/admin/accounts/${id}/${action}`);
  }

  setRole(id: number, role: Role): Promise<void> {
    return this.api.put(`/admin/accounts/${id}/role`, { role });
  }

  settings(): Promise<InstanceSettings> {
    return this.api.get<InstanceSettings>('/admin/settings');
  }

  setSignupMode(signupMode: SignupMode): Promise<InstanceSettings> {
    return this.api.put<InstanceSettings>('/admin/settings', { signupMode });
  }

  setRequireOwnKey(requireOwnKey: boolean): Promise<InstanceSettings> {
    return this.api.put<InstanceSettings>('/admin/settings', { requireOwnKey });
  }
}
