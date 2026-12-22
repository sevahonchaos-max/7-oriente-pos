import { nucleo } from "./nucleo.js";

/**
 * Ejecuta una acción de negocio.
 * @param {any} state
 * @param {string} action
 * @param {any} args
 * @param {number} now
 * @returns {any}
 */
export function dispatch(state, action, args, now) {
  const r = nucleo(now, 0).actions[action](state, ...args);
  return r.users ? { state: r } : r;
}

/**
 * Cuenta de una mesa.
 * @param {any} state
 * @param {any} table
 * @param {number} at
 * @returns {any}
 */
export function bill(state, table, at) {
  return nucleo(at, 0).tableBill(state, table, at);
}
