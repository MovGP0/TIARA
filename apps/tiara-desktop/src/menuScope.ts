/** Find the nearest window with its own menu. Panes without menus use their parent. */
export function nearestMenuScope<T>(start: T | null, parent: (scope: T) => T | null, hasMenu: (scope: T) => boolean): T | null
{
  for (let scope = start; scope !== null; scope = parent(scope))
  {
    if (hasMenu(scope))
    {
      return scope;
    }
  }
  return null;
}

export interface MenuScope<T>
{
  owner: T | null;
  focused: T | null;
  modalActive: boolean;
  insideModal: boolean;
}

/** Only the focused window owns accelerators, within the active modal boundary. */
export function ownsMenuAccelerator<T>(scope: MenuScope<T>): boolean
{
  return (!scope.modalActive || scope.insideModal) && scope.owner === scope.focused;
}
