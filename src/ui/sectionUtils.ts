/**
 * Utility to enforce that a <details> section stays open when a feature is enabled.
 *
 * - If `enabled` is true: opens the section and prevents the user from collapsing it.
 * - If `enabled` is false: removes the lock so the user can open/close freely.
 *
 * Uses a WeakMap to track bound listeners so they can be cleanly removed.
 */

const lockedSections = new WeakMap<HTMLDetailsElement, EventListener>();

export function enforceSectionOpenState(
    detailsEl: HTMLDetailsElement | null,
    enabled: boolean
): void {
    if (!detailsEl) return;

    if (enabled) {
        // Force open
        detailsEl.open = true;

        // If not already locked, add a toggle guard
        if (!lockedSections.has(detailsEl)) {
            const guard: EventListener = (e: Event) => {
                if (!detailsEl.open) {
                    // Re-open synchronously — browser closes it first, then fires toggle
                    detailsEl.open = true;
                }
            };
            detailsEl.addEventListener('toggle', guard);
            lockedSections.set(detailsEl, guard);
        }
    } else {
        // Remove guard if it was previously set
        const existing = lockedSections.get(detailsEl);
        if (existing) {
            detailsEl.removeEventListener('toggle', existing);
            lockedSections.delete(detailsEl);
        }
    }
}

/**
 * Sync all reroll/dice sections in a container.
 * Finds the <details> that contains the given checkboxId and enforces its open state.
 */
export function syncDetailsSection(container: HTMLElement, checkboxId: string): void {
    const checkbox = container.querySelector(`#${checkboxId}`) as HTMLInputElement | null;
    if (!checkbox) return;

    const detailsEl = checkbox.closest('details') as HTMLDetailsElement | null;
    enforceSectionOpenState(detailsEl, checkbox.checked);

    // Also listen for future checkbox changes so the section locks/unlocks dynamically
    // Only attach once by checking for a data attribute marker
    if (!checkbox.dataset.sectionLockBound) {
        checkbox.dataset.sectionLockBound = '1';
        checkbox.addEventListener('change', () => {
            enforceSectionOpenState(detailsEl, checkbox.checked);
        });
    }
}
