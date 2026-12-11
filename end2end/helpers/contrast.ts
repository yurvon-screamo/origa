/** WCAG 2.1 contrast ratio for two computed CSS colors.
 *
 * Both arguments are `rgb()` strings from getComputedStyle. A translucent
 * color is rejected: a translucent boundary is not a visible one.
 */
export function contrastRatio(first: string, second: string): number {
  const channels = (color: string): number[] => {
    const match = color.match(/rgba?\(([^)]+)\)/);
    if (!match) throw new Error(`unexpected computed color: ${color}`);
    const parts = match[1].split(",").map((part) => Number(part.trim()));
    if (parts.length > 3 && parts[3] < 1) {
      throw new Error(`a translucent color is not a visible one: ${color}`);
    }
    return parts.slice(0, 3);
  };
  const luminance = (color: string): number => {
    const linear = channels(color).map((value) => {
      const channel = value / 255;
      return channel <= 0.03928
        ? channel / 12.92
        : ((channel + 0.055) / 1.055) ** 2.4;
    });
    return 0.2126 * linear[0] + 0.7152 * linear[1] + 0.0722 * linear[2];
  };
  const [a, b] = [luminance(first), luminance(second)];
  return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
}
