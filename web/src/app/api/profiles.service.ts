import { inject, Injectable } from '@angular/core';

import { ApiClient } from './api-client';
import { type TrackedProfile } from './models';

function path(instance: boolean): string {
  return instance ? '/admin/profiles' : '/profiles';
}

/** Personal follows and the separate list managed by admins. */
@Injectable({ providedIn: 'root' })
export class ProfilesService {
  private readonly api = inject(ApiClient);

  list(instance: boolean): Promise<TrackedProfile[]> {
    return this.api.get<TrackedProfile[]>(path(instance));
  }

  track(instance: boolean, username: string): Promise<void> {
    return this.api.post(path(instance), { username });
  }

  stopTracking(instance: boolean, id: number): Promise<void> {
    return this.api.delete(`${path(instance)}/${id}`);
  }
}
