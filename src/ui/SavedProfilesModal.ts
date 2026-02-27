import { persistenceService, type SavedProfile } from '../services/StatePersistenceService';

export class SavedProfilesModal {
    private element: HTMLElement;

    constructor(
        private tabName: string,
        private getCurrentState: () => any, // Any serialization type
        private onLoadProfile: (profileData: any) => void
    ) {
        this.element = this.createModalElement();
        document.body.appendChild(this.element);
        this.bindEvents();
    }

    private createModalElement(): HTMLElement {
        const overlay = document.createElement('div');
        overlay.className = 'modal-overlay';

        overlay.innerHTML = `
      <div class="modal-content">
        <div class="modal-header">
          <h2>Saved Profiles</h2>
          <button class="modal-close">&times;</button>
        </div>
        <div class="modal-body">
          <div style="display: flex; gap: 8px; margin-bottom: 16px;">
            <input type="text" id="new-profile-name" class="form-control" placeholder="Profile name..." style="flex: 1;">
            <button id="save-profile-btn" class="btn btn--primary">Save Current</button>
          </div>
          <hr style="border: 0; border-top: 1px solid var(--color-border); margin: 16px 0;">
          <div class="profile-list" id="profile-list-container">
            <!-- Profiles rendered here -->
          </div>
        </div>
      </div>
    `;

        return overlay;
    }

    private bindEvents() {
        const closeBtn = this.element.querySelector('.modal-close');
        closeBtn?.addEventListener('click', () => this.close());

        this.element.addEventListener('click', (e) => {
            if (e.target === this.element) this.close();
        });

        const saveBtn = this.element.querySelector('#save-profile-btn');
        const nameInput = this.element.querySelector('#new-profile-name') as HTMLInputElement;

        saveBtn?.addEventListener('click', () => {
            const name = nameInput.value.trim();
            if (!name) return;

            const state = this.getCurrentState();
            persistenceService.saveProfile(this.tabName, name, state);
            nameInput.value = '';
            this.renderProfiles();
        });
    }

    private renderProfiles() {
        const container = this.element.querySelector('#profile-list-container');
        if (!container) return;

        const profiles = persistenceService.getProfiles(this.tabName);

        if (profiles.length === 0) {
            container.innerHTML = '<div style="text-align: center; color: var(--color-text-light); padding: 16px;">No saved profiles.</div>';
            return;
        }

        container.innerHTML = '';

        profiles.forEach(profile => {
            const item = document.createElement('div');
            item.className = 'profile-item';

            const dateStr = new Date(profile.timestamp).toLocaleString();

            item.innerHTML = `
        <div class="profile-info">
          <span class="profile-name">${this.escapeHtml(profile.name)}</span>
          <span class="profile-date">${dateStr}</span>
        </div>
        <div class="profile-actions">
          <button class="btn btn--sm btn--primary load-btn" data-id="${profile.id}">Load</button>
          <button class="btn btn--sm btn--danger delete-btn" data-id="${profile.id}">Delete</button>
        </div>
      `;

            container.appendChild(item);
        });

        // Bind action buttons
        container.querySelectorAll('.load-btn').forEach(btn => {
            btn.addEventListener('click', (e) => {
                const id = (e.currentTarget as HTMLElement).dataset.id;
                if (id) {
                    const profile = persistenceService.loadProfile(this.tabName, id);
                    if (profile) {
                        this.onLoadProfile(profile);
                        this.close();
                    }
                }
            });
        });

        container.querySelectorAll('.delete-btn').forEach(btn => {
            btn.addEventListener('click', (e) => {
                const id = (e.currentTarget as HTMLElement).dataset.id;
                if (id) {
                    persistenceService.deleteProfile(this.tabName, id);
                    this.renderProfiles();
                }
            });
        });
    }

    private escapeHtml(unsafe: string) {
        return unsafe
            .replace(/&/g, "&amp;")
            .replace(/</g, "&lt;")
            .replace(/>/g, "&gt;")
            .replace(/"/g, "&quot;")
            .replace(/'/g, "&#039;");
    }

    public open() {
        this.renderProfiles();
        this.element.classList.add('active');
    }

    public close() {
        this.element.classList.remove('active');
    }
}
