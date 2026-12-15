// The line at the top of Home: picked at random from a set that suits the time and day.

type Period = "late" | "early" | "morning" | "afternoon" | "evening" | "night";

const LINES: Record<Period, string[]> = {
  late: ["Late night listening", "Still up?", "Songs for the small hours", "The quiet hours"],
  early: ["Up early", "Good morning", "First song of the day?", "Ease into the day"],
  morning: ["Good morning", "Morning, what's playing?", "Start the day with a song", "Morning soundtrack"],
  afternoon: ["Good afternoon", "Afternoon soundtrack", "Keep the day moving", "Time for a good song?"],
  evening: ["Good evening", "Wind down with something good", "Evening soundtrack", "How about some music?"],
  night: ["Good evening", "Night mode", "One more song?", "Lights low, volume up"],
};

function periodOf(hour: number): Period {
  if (hour < 5) return "late";
  if (hour < 8) return "early";
  if (hour < 12) return "morning";
  if (hour < 17) return "afternoon";
  if (hour < 21) return "evening";
  return "night";
}

/** Extra lines for particular days. After midnight still counts as the night before. */
function dayLines(period: Period, now: Date): string[] {
  const day = new Date(now.getTime() - 5 * 3600_000).getDay();
  const dayPart = period === "morning" || period === "afternoon";
  const nightPart = period === "evening" || period === "night" || period === "late";
  if (day === 1 && period === "morning") return ["Happy Monday", "New week, new queue"];
  if (day === 5 && nightPart) return ["Friday night", "It's Friday, turn it up"];
  if (day === 6 && nightPart) return ["Saturday night"];
  if (day === 0 && dayPart) return ["Slow Sunday", "Sunday soundtrack"];
  if (day === 6 && dayPart) return ["Happy Saturday", "Weekend listening"];
  return [];
}

let chosen = { key: "", line: "" };

/** Stays the same until the part of the day changes or Crate restarts, and never repeats the last one. */
export function greeting(now = new Date()): string {
  const period = periodOf(now.getHours());
  const key = `${now.toDateString()} ${period}`;
  if (chosen.key !== key) {
    const last = localStorage.getItem("greeting");
    const lines = [...LINES[period], ...dayLines(period, now)].filter((l) => l !== last);
    chosen = { key, line: lines[Math.floor(Math.random() * lines.length)] };
    localStorage.setItem("greeting", chosen.line);
  }
  return chosen.line;
}
