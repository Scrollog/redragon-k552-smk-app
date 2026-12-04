/**
 * Sends values one at a time, and only the latest one: while a slider moves, the values in
 * between are skipped. At most 10 per second.
 */
export class LatestSender<T> {
  private next: { value: T } | null = null;
  private busy = false;

  constructor(
    private readonly send: (value: T) => Promise<void>,
    private readonly onfail: (error: unknown) => void,
    /** Nothing left to send. */
    private readonly onidle: () => void = () => {},
    private readonly every = 100,
  ) {}

  push(value: T): void {
    this.next = { value };
    if (!this.busy) void this.run();
  }

  private async run(): Promise<void> {
    this.busy = true;
    while (this.next) {
      const { value } = this.next;
      this.next = null;
      const pause = new Promise((done) => setTimeout(done, this.every));
      try {
        await this.send(value);
      } catch (error) {
        this.next = null;
        this.onfail(error);
      }
      await pause;
    }
    this.busy = false;
    this.onidle();
  }
}
