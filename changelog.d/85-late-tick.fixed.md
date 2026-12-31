- **A late timer no longer fills the disk** (#85). When a scheduled job's time had already passed before Headla looked at it, for example
  because the computer slept, Headla repeated the same warning without an end and did not run that schedule again until a restart. It
  now reports the missed time once and goes on.
