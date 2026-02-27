import { storageService } from './StorageService';

export interface SavedProfile<T> {
    id: string;
    name: string;
    timestamp: string;
    data: T;
}

const AUTOSAVE_KEY_PREFIX = 'warcrow_autosave_';
const PROFILES_KEY_PREFIX = 'warcrow_profiles_';

export class StatePersistenceService {
    /**
     * Save the current state to the auto-save slot
     */
    autoSave<T>(tabName: string, serializedState: T): boolean {
        return storageService.save(`${AUTOSAVE_KEY_PREFIX}${tabName}`, serializedState);
    }

    /**
     * Load the auto-saved state
     */
    loadAutoSave<T>(tabName: string): T | null {
        return storageService.load<T>(`${AUTOSAVE_KEY_PREFIX}${tabName}`);
    }

    /**
     * Save the current state as a named profile
     */
    saveProfile<T>(tabName: string, profileName: string, serializedState: T): boolean {
        const profiles = this.getProfiles<T>(tabName);
        const newProfile: SavedProfile<T> = {
            id: crypto.randomUUID(),
            name: profileName,
            timestamp: new Date().toISOString(),
            data: serializedState
        };

        // Replace if name matches, or append
        const existingIndex = profiles.findIndex(p => p.name === profileName);
        if (existingIndex >= 0) {
            profiles[existingIndex] = newProfile;
        } else {
            profiles.push(newProfile);
        }

        return storageService.save(`${PROFILES_KEY_PREFIX}${tabName}`, profiles);
    }

    /**
     * Load a specific profile by ID
     */
    loadProfile<T>(tabName: string, profileId: string): T | null {
        const profiles = this.getProfiles<T>(tabName);
        const profile = profiles.find(p => p.id === profileId);
        return profile ? profile.data : null;
    }

    /**
     * Get all formatted profiles for a tab
     */
    getProfiles<T>(tabName: string): SavedProfile<T>[] {
        return storageService.load<SavedProfile<T>[]>(`${PROFILES_KEY_PREFIX}${tabName}`) || [];
    }

    /**
     * Delete a specific profile
     */
    deleteProfile<T>(tabName: string, profileId: string): boolean {
        const profiles = this.getProfiles<T>(tabName);
        const filtered = profiles.filter(p => p.id !== profileId);
        return storageService.save(`${PROFILES_KEY_PREFIX}${tabName}`, filtered);
    }
}

export const persistenceService = new StatePersistenceService();
