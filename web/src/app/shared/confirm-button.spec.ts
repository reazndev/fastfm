import { TestBed } from '@angular/core/testing';
import { RubyMotion } from '@reazndev/ruby-ui';

import { ConfirmButton } from './confirm-button';

describe('ConfirmButton', () => {
  beforeEach(() => {
    vi.stubGlobal(
      'ResizeObserver',
      class {
        observe = vi.fn();
        unobserve = vi.fn();
        disconnect = vi.fn();
      },
    );
  });
  afterEach(() => vi.unstubAllGlobals());

  it('emits only after the second click', async () => {
    expect.hasAssertions();
    TestBed.inject(RubyMotion).setSpeed(0);
    const fixture = TestBed.createComponent(ConfirmButton);
    fixture.componentRef.setInput('label', 'Revoke');
    fixture.componentRef.setInput('question', 'Sure?');
    fixture.componentRef.setInput('confirmLabel', 'Revoke key');
    let confirmed = 0;
    fixture.componentInstance.confirmed.subscribe(() => confirmed++);
    await fixture.whenStable();
    const element: unknown = fixture.nativeElement;
    if (!(element instanceof HTMLElement)) {
      throw new Error('Expected a button host element');
    }
    element.querySelector('button')?.click();
    await fixture.whenStable();
    expect(confirmed).toBe(0);
    await vi.waitFor(() => expect(document.body.textContent).toContain('Sure?'));
    document.querySelector<HTMLButtonElement>('button[variant="danger"]')?.click();
    await fixture.whenStable();
    expect(confirmed).toBe(1);
    await vi.waitFor(() => expect(document.body.textContent).not.toContain('Sure?'));
  });
});
