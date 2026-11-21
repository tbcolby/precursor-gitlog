//! Demo log shown until a real one is imported. Invented people and
//! addresses (`example.com`); written in `git log` format and run through the
//! same parser as an import.

pub const SAMPLE_LOG: &str = "\
commit a1b2c3d4e5f6a7b8c9d0e1f2a3b4c5d6e7f8a9b0 (HEAD -> main, tag: v0.1)
Author: Alice Chen <alice@example.com>
Date:   Fri Feb 13 09:15:03 2026 -0800

    Add a git log viewer

    Parses `git log` text received over the LAN and lists the commits.
    Search covers hash, author and message.

commit b2c3d4e5f6a7b8c9d0e1f2a3b4c5d6e7f8a9b0c1
Author: Bob Martinez <bob@example.com>
Date:   Thu Feb 12 16:42:10 2026 -0800

    Fix scroll bounds in the commit list

commit c3d4e5f6a7b8c9d0e1f2a3b4c5d6e7f8a9b0c1d2
Merge: d4e5f6a b8c9d0e
Author: Carol Zhang <carol@example.com>
Date:   Wed Feb 11 14:30:44 2026 -0800

    Merge branch 'detail-view'

commit d4e5f6a7b8c9d0e1f2a3b4c5d6e7f8a9b0c1d2e3
Author: Alice Chen <alice@example.com>
Date:   Tue Feb 10 11:05:00 2026 -0800

    Implement the detail view with word wrap

    Long messages scroll with Up and Down; Left and Right step to the
    previous or next commit.

commit e5f6a7b8c9d0e1f2a3b4c5d6e7f8a9b0c1d2e3f4
Author: Dave Wilson <dave@example.com>
Date:   Mon Feb 9 08:20:31 2026 -0800

    Add keyboard navigation for the list

commit f6a7b8c9d0e1f2a3b4c5d6e7f8a9b0c1d2e3f4a5
Author: Carol Zhang <carol@example.com>
Date:   Sun Feb 8 17:55:12 2026 -0800

    Add header and footer helpers

commit a7b8c9d0e1f2a3b4c5d6e7f8a9b0c1d2e3f4a5b6
Author: Alice Chen <alice@example.com>
Date:   Sat Feb 7 13:10:48 2026 -0800

    Parse git log into Commit structs

commit b8c9d0e1f2a3b4c5d6e7f8a9b0c1d2e3f4a5b6c7
Author: Dave Wilson <dave@example.com>
Date:   Fri Feb 6 10:00:09 2026 -0800

    Initial project skeleton

commit c9d0e1f2a3b4c5d6e7f8a9b0c1d2e3f4a5b6c7d8
Author: Eve Adams <eve@example.com>
Date:   Thu Feb 5 09:30:00 2026 -0800

    Add search by keyword

commit d0e1f2a3b4c5d6e7f8a9b0c1d2e3f4a5b6c7d8e9
Author: Eve Adams <eve@example.com>
Date:   Wed Feb 4 15:45:27 2026 -0800

    Handle accented names: Zoë, José, Łukasz
";
