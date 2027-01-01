- **Background jobs go on after a short database outage** (#86). When PostgreSQL could not be reached for some seconds, the job worker ended
  and no mail, webhook or scheduled job ran until Headla was started again. The worker now starts again by itself as soon as the database
  answers.
