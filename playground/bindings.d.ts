export default function init(): Promise<unknown>;
export function generate(input: string, progress: (n: number) => void): string;
export function replay(lines: string): string;
