type Owner = "schematic" | "netlist";

/** One shared native dialog, including its pending open and modeless callers. */
export class ModalEntry<T extends { session: string }>
{
  private title: string;
  constructor(title = "Analysis Options")
  {
    this.title = title;
  }
  private current: { owner: Owner; session: string | null; finish: () => void } | null = null;
  get active(): boolean
  {
    return this.current !== null;
  }

  async open(owner: Owner, provider: () => Promise<T | null>, present: (info: T) => void): Promise<void>
  {
    if (this.current)
    {
      throw new Error(`${this.title} is already open.`);
    }
    let finish!: () => void;
    const closed = new Promise<void>((resolve) => { finish = resolve; });
    const current = { owner, session: null as string | null, finish };
    this.current = current;
    try
    {
      const info = await provider();
      if (!info)
      {
        throw new Error(`${this.title} did not open.`);
      }
      current.session = info.session;
      present(info);
      if (owner === "netlist")
      {
        await closed;
      }
    }
    catch (reason)
    {
      if (this.current === current)
      {
        this.current = null;
        current.finish();
      }
      throw reason;
    }
  }

  close(session: string): Owner | null
  {
    if (!this.current || this.current.session !== session)
    {
      return null;
    }
    const current = this.current; this.current = null; current.finish();
    return current.owner;
  }
}
