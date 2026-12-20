/** The ticked entries of a list. Recipients and drafts select the same way. */
export class Selection {
  ids = $state<number[]>([]);

  has = (id: number) => this.ids.includes(id);
  /** Every one of these is ticked (false for an empty list). */
  all = (ids: number[]) => ids.length > 0 && ids.every(this.has);
  some = (ids: number[]) => ids.some(this.has);

  toggle = (id: number, on: boolean) => {
    this.ids = on ? [...this.ids.filter((i) => i !== id), id] : this.ids.filter((i) => i !== id);
  };
  toggleAll = (ids: number[], on: boolean) => {
    this.ids = on ? [...new Set([...this.ids, ...ids])] : this.ids.filter((i) => !ids.includes(i));
  };
  clear = () => {
    this.ids = [];
  };
}
