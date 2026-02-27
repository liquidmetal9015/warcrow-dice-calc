/**
 * CombatUI - UI rendering and management for Combat tab
 */
import type { SharedServices } from '../../core/types';
import type { CombatStateData } from './CombatState';
import { CombatSummary } from './components/CombatSummary';
import { CombatCharts } from './components/CombatCharts';
import { syncDetailsSection } from '../../ui/sectionUtils';

export class CombatUI {
  private container: HTMLElement;
  private services: SharedServices;
  private summary: CombatSummary;
  private charts: CombatCharts;

  constructor(container: HTMLElement, services: SharedServices) {
    this.container = container;
    this.services = services;

    // Initialize components
    const summaryEl = this.container.querySelector('#combat-summary') as HTMLElement;
    this.summary = new CombatSummary(summaryEl, services.icons);
    this.charts = new CombatCharts(services.charts);
  }

  /**
   * Render the combat state
   */
  render(state: CombatStateData): void {
    this.updateTimestamp(state.lastResults?.timestamp);

    if (state.isSimulating) {
      this.showLoading();
      return;
    }

    const totals = {
      attacker: Object.values(state.attackerPool).reduce((s, c) => s + c, 0),
      defender: Object.values(state.defenderPool).reduce((s, c) => s + c, 0)
    };

    if (totals.attacker === 0 && totals.defender === 0) {
      this.showEmptyState();
      return;
    }

    if (!state.lastResults) {
      this.showLoading();
      return;
    }

    // Render results
    this.showResults(state.lastResults);
  }

  /**
   * Show loading state
   */
  showLoading(): void {
    this.setResultsVisibility(true);
    this.summary.renderLoading();
  }

  /**
   * Show empty state
   */
  showEmptyState(): void {
    this.setResultsVisibility(false);
    this.summary.renderEmpty();
    this.updateTimestamp('');
  }

  /**
   * Show combat results
   */
  showResults(results: any): void {
    this.setResultsVisibility(true);
    this.summary.render(results);
    this.charts.render(results);
  }

  /**
   * Update timestamp display
   */
  private updateTimestamp(timestamp?: string): void {
    const ts = this.container.querySelector('#combat-results-timestamp') as HTMLElement;
    if (ts) ts.textContent = timestamp || '';
  }

  /**
   * Set visibility of results section
   */
  private setResultsVisibility(visible: boolean): void {
    const summary = this.container.querySelector('#combat-summary') as HTMLElement;
    const chartContainers = this.container.querySelectorAll('.chart-container');

    if (summary) summary.classList.toggle('hidden', !visible);
    chartContainers.forEach(container => {
      (container as HTMLElement).classList.toggle('hidden', !visible);
    });
  }

  public syncInputs(state: CombatStateData): void {
    const syncDice = (pool: any, poolAttr: string) => {
      Object.entries(pool).forEach(([color, count]) => {
        const types = this.container.querySelectorAll(`.dice-type[data-pool="${poolAttr}"]`);
        types.forEach(el => {
          const label = (el as HTMLElement).dataset.color;
          if (label === color) {
            const countEl = el.querySelector('.dice-count');
            if (countEl) countEl.textContent = String(count);
          }
        });
      });
    };
    syncDice(state.attackerPool, 'attacker');
    syncDice(state.defenderPool, 'defender');

    const disarmedEl = this.container.querySelector('#attacker-disarmed') as HTMLInputElement | null;
    if (disarmedEl) disarmedEl.checked = !!state.attackerDisarmed;
    const vulnerableEl = this.container.querySelector('#defender-vulnerable') as HTMLInputElement | null;
    if (vulnerableEl) vulnerableEl.checked = !!state.defenderVulnerable;

    const syncRepeatRoll = (config: any, prefix: string) => {
      const enable = this.container.querySelector(`#${prefix}-repeat-roll-section #enable-repeat-roll`) as HTMLInputElement | null;
      if (enable && config) enable.checked = !!config.enabled;
      const condRadios = this.container.querySelectorAll(`input[name="${prefix}-reroll-condition"]`) as NodeListOf<HTMLInputElement>;
      if (condRadios.length && config) {
        const targetValue = config.condition.type === 'BelowExpected'
          ? `below-expected-${config.condition.symbol}`
          : 'below-expected-hits';
        condRadios.forEach(r => r.checked = (r.value === targetValue));
      }
    };
    syncRepeatRoll(state.attackerRepeatRollConfig, 'attacker');
    syncRepeatRoll(state.defenderRepeatRollConfig, 'defender');

    const syncRepeatDice = (config: any, prefix: string) => {
      const enable = this.container.querySelector(`#${prefix}-repeat-dice-section #enable-repeat-dice`) as HTMLInputElement | null;
      if (enable && config) enable.checked = !!config.enabled;
      const maxDiceInput = this.container.querySelector(`#${prefix}-repeat-dice-section #max-dice-reroll`) as HTMLInputElement | null;
      if (maxDiceInput && config) maxDiceInput.value = String(config.maxDiceToReroll);
      const hollowCheckbox = this.container.querySelector(`#${prefix}-repeat-dice-section #count-hollow-as-filled`) as HTMLInputElement | null;
      if (hollowCheckbox && config) hollowCheckbox.checked = !!config.countHollowAsFilled;
      const priorityRadios = this.container.querySelectorAll(`input[name="${prefix}-priority-mode"]`) as NodeListOf<HTMLInputElement>;
      if (priorityRadios.length && config) {
        priorityRadios.forEach(r => r.checked = (r.value === config.priorityMode));
      }
    };
    syncRepeatDice(state.attackerRepeatDiceConfig, 'attacker');
    syncRepeatDice(state.defenderRepeatDiceConfig, 'defender');

    // Enforce section open state based on enabled flags
    (
      [
        ['attacker-repeat-roll-section', 'enable-repeat-roll'],
        ['attacker-repeat-dice-section', 'enable-repeat-dice'],
        ['defender-repeat-roll-section', 'enable-repeat-roll'],
        ['defender-repeat-dice-section', 'enable-repeat-dice'],
      ] as [string, string][]
    ).forEach(([sectionId, checkboxId]) => {
      const section = this.container.querySelector(`#${sectionId}`) as HTMLElement | null;
      if (!section) return;
      const checkbox = section.querySelector(`#${checkboxId}`) as HTMLInputElement | null;
      if (!checkbox) return;
      const detailsEl = section as HTMLDetailsElement;
      if (checkbox.checked) {
        detailsEl.open = true;
      }
      // Bind once via syncDetailsSection (it handles the guard + future toggle prevention)
      syncDetailsSection(section, checkboxId);
    });
  }
}

