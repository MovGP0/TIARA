import { Icon } from "../Icon";
import { Rsx } from "../instruments/Rsx";
import type { Send } from "./Lessons";
import type { Report } from "./types";

export function duration(seconds: number)
{
  return [Math.floor(seconds / 3600), Math.floor(seconds / 60) % 60, seconds % 60]
    .map(value => String(value).padStart(2, "0")).join(":");
}

export function Unlock({ send }: { send: Send })
{
  return <Rsx view="LessonUnlock" snapshot={{}} send={send} slots={{ locked: <Icon name="locked" /> }} />;
}

export function GradeTable({ report }: { report: Report })
{
  return <Rsx view="LessonGradeTable" snapshot={report} />;
}

export function Results({ report, elapsed, send, classSize }: { report: Report; elapsed: number; send: Send; classSize: number })
{
  return <Rsx view="LessonResults" snapshot={{ report, elapsed, classSize }} send={send} />;
}
