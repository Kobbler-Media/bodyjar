package org.bluray.ti;

import javax.tv.service.Service;

public interface Title extends Service {
    PlayList[] getPlayLists();

    boolean hasAutoPlayList();
}
